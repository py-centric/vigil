use crate::collectors::state::AppState;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(serde::Deserialize)]
struct OrgInfo {
    name: String,
}

#[derive(serde::Deserialize)]
struct OrgsResponse {
    orgs: Vec<OrgInfo>,
}

#[derive(serde::Deserialize)]
struct BucketInfo {
    name: String,
}

#[derive(serde::Deserialize)]
struct BucketsResponse {
    buckets: Vec<BucketInfo>,
}

/// Spawns a background Tokio task polling InfluxDB organizations and buckets into `state`.
pub fn start_influxdb_collector(
    uri: String,
    token: Option<String>,
    state: Arc<Mutex<AppState>>,
    shutdown: Arc<AtomicBool>,
) {
    tokio::spawn(async move {
        loop {
            if shutdown.load(Ordering::SeqCst) {
                tracing::info!("InfluxDB collector shutting down gracefully");
                break;
            }
            match fetch_all(&uri, &token, &state).await {
                Ok(_) => {
                    if let Ok(mut s) = state.lock() {
                        s.influxdb_online = true;
                    }
                }
                Err(e) => {
                    tracing::error!("InfluxDB collector error: {:?}", e);
                    if let Ok(mut s) = state.lock() {
                        s.influxdb_online = false;
                        let err_msg = format!("InfluxDB Error: {}", e);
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

/// Execute one synchronous InfluxDB collection cycle against `uri`.
pub async fn fetch_all(
    uri: &str,
    token: &Option<String>,
    state: &Arc<Mutex<AppState>>,
) -> anyhow::Result<()> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()?;

    let auth_token = token.as_deref().unwrap_or("").trim();

    // Test connection with /ping or /health
    let health_url = format!("{}/health", uri);
    let health_resp = tokio::time::timeout(Duration::from_secs(5), client.get(&health_url).send())
        .await
        .map_err(|_| anyhow::anyhow!("Timeout connecting to InfluxDB /health"))??;
    if !health_resp.status().is_success() {
        anyhow::bail!("InfluxDB /health returned {}", health_resp.status());
    }

    // Fetch Orgs
    let orgs_url = format!("{}/api/v2/orgs", uri);
    let mut org_names = Vec::new();
    let orgs_resp = tokio::time::timeout(
        Duration::from_secs(5),
        client
            .get(&orgs_url)
            .header("Authorization", format!("Token {}", auth_token))
            .send(),
    )
    .await
    .map_err(|_| anyhow::anyhow!("Timeout connecting to InfluxDB /api/v2/orgs"))??;

    if orgs_resp.status().is_success() {
        let data = tokio::time::timeout(Duration::from_secs(5), orgs_resp.json::<OrgsResponse>())
            .await
            .map_err(|_| anyhow::anyhow!("Timeout parsing InfluxDB orgs response"))??;
        for o in data.orgs {
            org_names.push(o.name);
        }
    } else {
        anyhow::bail!("InfluxDB /api/v2/orgs returned {}", orgs_resp.status());
    }

    // Fetch Buckets
    let buckets_url = format!("{}/api/v2/buckets", uri);
    let mut bucket_names = Vec::new();
    let buckets_resp = tokio::time::timeout(
        Duration::from_secs(5),
        client
            .get(&buckets_url)
            .header("Authorization", format!("Token {}", auth_token))
            .send(),
    )
    .await
    .map_err(|_| anyhow::anyhow!("Timeout connecting to InfluxDB /api/v2/buckets"))??;

    if buckets_resp.status().is_success() {
        let data = tokio::time::timeout(
            Duration::from_secs(5),
            buckets_resp.json::<BucketsResponse>(),
        )
        .await
        .map_err(|_| anyhow::anyhow!("Timeout parsing InfluxDB buckets response"))??;
        for b in data.buckets {
            if !b.name.starts_with('_') {
                // skip internal
                bucket_names.push(b.name);
            }
        }
    } else {
        anyhow::bail!(
            "InfluxDB /api/v2/buckets returned {}",
            buckets_resp.status()
        );
    }

    if let Ok(mut s) = state.lock() {
        s.influxdb_orgs = org_names;
        s.influxdb_buckets = bucket_names;
    }

    Ok(())
}
