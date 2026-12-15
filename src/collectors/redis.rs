use crate::collectors::state::AppState;
use redis::AsyncCommands;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Spawns a background Tokio task polling Redis keys, memory stats, and streams into `state`.
pub fn start_redis_collector(uri: String, state: Arc<Mutex<AppState>>, shutdown: Arc<AtomicBool>) {
    tokio::spawn(async move {
        loop {
            if shutdown.load(Ordering::SeqCst) {
                tracing::info!("Redis collector shutting down gracefully");
                break;
            }
            match fetch_all(&uri, &state).await {
                Ok(_) => {
                    if let Ok(mut s) = state.lock() {
                        s.redis_online = true;
                    }
                }
                Err(e) => {
                    tracing::error!("Redis collector error: {:?}", e);
                    if let Ok(mut s) = state.lock() {
                        s.redis_online = false;
                        let err_msg = format!("Redis Error: {}", e);
                        if s.logs.is_empty() || s.logs.last() != Some(&err_msg) {
                            if s.logs.len() > 100 {
                                s.logs.remove(0);
                            }
                            s.logs.push(err_msg);
                        }
                    }
                }
            }
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(5)) => {}
                _ = async {
                    while !shutdown.load(Ordering::SeqCst) {
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                } => break,
            }
        }
    });
}

/// Execute one synchronous Valkey / Redis collection cycle against `uri`.
pub async fn fetch_all(uri: &str, state: &Arc<Mutex<AppState>>) -> anyhow::Result<()> {
    tracing::debug!("Redis: connecting to {}", uri);
    let client = redis::Client::open(uri)?;
    let mut con = tokio::time::timeout(
        Duration::from_secs(5),
        client.get_multiplexed_tokio_connection(),
    )
    .await
    .map_err(|_| anyhow::anyhow!("Timeout connecting to Redis"))??;

    // Set response timeout on the connection
    con.set_response_timeout(Duration::from_secs(3));

    let info: String = tokio::time::timeout(
        Duration::from_secs(3),
        redis::cmd("INFO").query_async(&mut con),
    )
    .await
    .map_err(|_| anyhow::anyhow!("Timeout executing INFO"))??;
    let mut memory_human = String::from("0KB");
    for line in info.lines() {
        if line.starts_with("used_memory_human:") {
            memory_human = line.trim_start_matches("used_memory_human:").to_string();
        }
    }

    let mut db_count = 16;
    let db_conf: Result<Vec<String>, _> = tokio::time::timeout(
        Duration::from_secs(3),
        redis::cmd("CONFIG")
            .arg("GET")
            .arg("databases")
            .query_async(&mut con),
    )
    .await
    .map_err(|_| anyhow::anyhow!("Timeout executing CONFIG GET"))?;
    if let Ok(conf) = db_conf {
        if conf.len() == 2 {
            db_count = conf[1].parse::<usize>().unwrap_or(16);
        }
    }

    if let Ok(mut s) = state.lock() {
        s.redis_dbs = db_count;
        s.redis_mem = memory_human;
    }

    // Try to get active DBs
    let keyspace: String = tokio::time::timeout(
        Duration::from_secs(3),
        redis::cmd("INFO").arg("keyspace").query_async(&mut con),
    )
    .await
    .map_err(|_| anyhow::anyhow!("Timeout executing INFO keyspace"))??;
    let mut active_dbs = vec![];
    for line in keyspace.lines() {
        if line.starts_with("db") {
            if let Some(num_str) = line.split(':').next().and_then(|s| s.strip_prefix("db")) {
                if let Ok(num) = num_str.parse::<usize>() {
                    active_dbs.push(num);
                }
            }
        }
    }

    // Fetch only active DBs (those reported by INFO keyspace). If none, check db0 as a sample.
    let dbs_to_fetch = if active_dbs.is_empty() {
        vec![0]
    } else {
        active_dbs
    };
    for db_idx in dbs_to_fetch {
        tracing::debug!("Redis: selecting DB {}", db_idx);
        let _: redis::Value = tokio::time::timeout(
            Duration::from_secs(3),
            redis::cmd("SELECT").arg(db_idx).query_async(&mut con),
        )
        .await
        .map_err(|_| anyhow::anyhow!("Timeout selecting DB"))??;

        let mut keys: Vec<String> = vec![];
        let scan_res: Result<(String, Vec<String>), _> = tokio::time::timeout(
            Duration::from_secs(3),
            redis::cmd("SCAN")
                .arg("0")
                .arg("COUNT")
                .arg("20")
                .query_async(&mut con),
        )
        .await
        .map_err(|_| anyhow::anyhow!("Timeout executing SCAN"))?;
        if let Ok(iter) = scan_res {
            keys = iter.1;
        }
        let mut typed_keys = vec![];

        for key in keys.iter().take(20) {
            let key_type: String = tokio::time::timeout(
                Duration::from_secs(3),
                redis::cmd("TYPE").arg(key as &str).query_async(&mut con),
            )
            .await
            .map_err(|_| anyhow::anyhow!("Timeout executing TYPE"))??;
            typed_keys.push((key.clone(), key_type.clone()));

            let val_str = match key_type.as_str() {
                "string" => {
                    let v: String =
                        tokio::time::timeout(Duration::from_secs(3), con.get(key as &str))
                            .await
                            .map_err(|_| anyhow::anyhow!("Timeout executing GET"))?
                            .unwrap_or_else(|_| "".to_string());
                    v
                }
                "hash" => {
                    let v: std::collections::HashMap<String, String> =
                        tokio::time::timeout(Duration::from_secs(3), con.hgetall(key as &str))
                            .await
                            .map_err(|_| anyhow::anyhow!("Timeout executing HGETALL"))?
                            .unwrap_or_default();
                    format!("{:?}", v)
                }
                "list" => {
                    let v: Vec<String> = tokio::time::timeout(
                        Duration::from_secs(3),
                        con.lrange(key as &str, 0, 10),
                    )
                    .await
                    .map_err(|_| anyhow::anyhow!("Timeout executing LRANGE"))?
                    .unwrap_or_default();
                    format!("{:?}", v)
                }
                "set" => {
                    let v: Vec<String> =
                        tokio::time::timeout(Duration::from_secs(3), con.smembers(key as &str))
                            .await
                            .map_err(|_| anyhow::anyhow!("Timeout executing SMEMBERS"))?
                            .unwrap_or_default();
                    format!("{:?}", v)
                }
                "zset" => {
                    let v: Vec<(String, f64)> = tokio::time::timeout(
                        Duration::from_secs(3),
                        con.zrange_withscores(key as &str, 0, 10),
                    )
                    .await
                    .map_err(|_| anyhow::anyhow!("Timeout executing ZRANGE"))?
                    .unwrap_or_default();
                    format!("{:?}", v)
                }
                "stream" => {
                    let v: Vec<redis::streams::StreamRangeReply> = tokio::time::timeout(
                        Duration::from_secs(3),
                        redis::cmd("XRANGE")
                            .arg(key as &str)
                            .arg("-")
                            .arg("+")
                            .arg("COUNT")
                            .arg("10")
                            .query_async(&mut con),
                    )
                    .await
                    .map_err(|_| anyhow::anyhow!("Timeout executing XRANGE"))?
                    .unwrap_or_default();
                    format!("{:?}", v)
                }
                _ => "(unsupported type)".to_string(),
            };

            if let Ok(mut s) = state.lock() {
                s.redis_vals.insert((db_idx, key.clone()), val_str);
            }
        }

        if let Ok(mut s) = state.lock() {
            s.redis_keys.insert(db_idx, typed_keys);
        }
    }

    // Fetch Redis Streams
    let streams: Vec<String> = tokio::time::timeout(
        Duration::from_secs(3),
        redis::cmd("KEYS").arg("stream:*").query_async(&mut con),
    )
    .await
    .map_err(|_| anyhow::anyhow!("Timeout executing KEYS"))?
    .unwrap_or_default();
    if let Ok(mut s) = state.lock() {
        s.redis_streams = streams.clone();
    }
    for stream in streams {
        let entries: Vec<String> = tokio::time::timeout(
            Duration::from_secs(3),
            redis::cmd("XRANGE")
                .arg(&stream)
                .arg("-")
                .arg("+")
                .arg("COUNT")
                .arg("20")
                .query_async(&mut con),
        )
        .await
        .map_err(|_| anyhow::anyhow!("Timeout executing XRANGE for stream"))?
        .unwrap_or_default();
        if let Ok(mut s) = state.lock() {
            s.redis_stream_entries.insert(stream, entries);
        }
    }

    Ok(())
}
