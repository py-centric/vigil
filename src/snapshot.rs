//! One-shot bounded infrastructure snapshot and Prometheus exposition exporter.

use crate::collectors;
use crate::collectors::state::AppState;
use crate::config::Config;
use crate::engine::{detect_engine, Engine};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Serializable single-shot health and telemetry snapshot across Vigil collectors.
#[derive(Debug, Clone, Serialize)]
pub struct VigilSnapshot {
    pub status: String,
    pub container_engine: Engine,
    pub valkey_online: bool,
    pub valkey_dbs: usize,
    pub valkey_memory: String,
    pub valkey_streams: usize,
    pub mongo_online: bool,
    pub mongo_dbs: Vec<String>,
    pub mongo_size: String,
    pub influxdb_online: bool,
    pub influxdb_orgs: Vec<String>,
    pub influxdb_buckets: Vec<String>,
    pub rabbitmq_online: bool,
    pub rabbitmq_queue_count: usize,
    pub kafka_online: bool,
    pub kafka_topics: Vec<String>,
    pub errors: Vec<String>,
}

/// Collect one concurrent telemetry pass across all configured collectors.
pub async fn collect_snapshot(config: &Config) -> VigilSnapshot {
    let state = Arc::new(Mutex::new(AppState::default()));
    let budget = Duration::from_secs(3);

    let (r_res, m_res, i_res, rq_res, k_res) = tokio::join!(
        tokio::time::timeout(budget, collectors::redis::fetch_all(&config.redis, &state)),
        tokio::time::timeout(
            budget,
            collectors::mongodb::fetch_all(&config.mongodb, &state)
        ),
        tokio::time::timeout(
            budget,
            collectors::influxdb::fetch_all(&config.influxdb, &config.influxdb_token, &state),
        ),
        tokio::time::timeout(
            budget,
            collectors::rabbitmq::fetch_all(&config.rabbitmq, &state)
        ),
        tokio::time::timeout(budget, collectors::kafka::fetch_all(&config.kafka, &state)),
    );

    let mut errors = Vec::new();
    let mut valkey_online = false;
    match r_res {
        Ok(Ok(())) => valkey_online = true,
        Ok(Err(e)) => errors.push(format!("valkey: {e}")),
        Err(_) => errors.push("valkey: timeout".to_string()),
    }
    let mut mongo_online = false;
    match m_res {
        Ok(Ok(())) => mongo_online = true,
        Ok(Err(e)) => errors.push(format!("mongodb: {e}")),
        Err(_) => errors.push("mongodb: timeout".to_string()),
    }
    let mut influxdb_online = false;
    match i_res {
        Ok(Ok(())) => influxdb_online = true,
        Ok(Err(e)) => errors.push(format!("influxdb: {e}")),
        Err(_) => errors.push("influxdb: timeout".to_string()),
    }
    let mut rabbitmq_online = false;
    match rq_res {
        Ok(Ok(())) => rabbitmq_online = true,
        Ok(Err(e)) => errors.push(format!("rabbitmq: {e}")),
        Err(_) => errors.push("rabbitmq: timeout".to_string()),
    }
    let mut kafka_online = false;
    match k_res {
        Ok(Ok(())) => kafka_online = true,
        Ok(Err(e)) => errors.push(format!("kafka: {e}")),
        Err(_) => errors.push("kafka: timeout".to_string()),
    }

    let snap = state.lock().map(|s| s.clone()).unwrap_or_default();
    let any_up =
        valkey_online || mongo_online || influxdb_online || rabbitmq_online || kafka_online;
    VigilSnapshot {
        status: if any_up { "ok" } else { "offline" }.to_string(),
        container_engine: detect_engine(),
        valkey_online,
        valkey_dbs: snap.redis_dbs,
        valkey_memory: snap.redis_mem,
        valkey_streams: snap.redis_streams.len(),
        mongo_online,
        mongo_dbs: snap.mongo_dbs,
        mongo_size: snap.mongo_db_size,
        influxdb_online,
        influxdb_orgs: snap.influxdb_orgs,
        influxdb_buckets: snap.influxdb_buckets,
        rabbitmq_online,
        rabbitmq_queue_count: snap.rabbitmq_queues.len(),
        kafka_online,
        kafka_topics: snap.kafka_topics,
        errors,
    }
}

/// Format a collected `VigilSnapshot` as Prometheus exposition metrics.
pub fn format_prometheus(snapshot: &VigilSnapshot) -> String {
    let b = |ok: bool| if ok { 1 } else { 0 };
    [
        "# HELP vigil_collector_up Backend collector reachability (1=up, 0=down)",
        "# TYPE vigil_collector_up gauge",
        &format!(
            "vigil_collector_up{{collector=\"valkey\"}} {}",
            b(snapshot.valkey_online)
        ),
        &format!(
            "vigil_collector_up{{collector=\"mongodb\"}} {}",
            b(snapshot.mongo_online)
        ),
        &format!(
            "vigil_collector_up{{collector=\"influxdb\"}} {}",
            b(snapshot.influxdb_online)
        ),
        &format!(
            "vigil_collector_up{{collector=\"rabbitmq\"}} {}",
            b(snapshot.rabbitmq_online)
        ),
        &format!(
            "vigil_collector_up{{collector=\"kafka\"}} {}",
            b(snapshot.kafka_online)
        ),
        "# HELP vigil_valkey_dbs Logical Valkey databases reported",
        "# TYPE vigil_valkey_dbs gauge",
        &format!("vigil_valkey_dbs {}", snapshot.valkey_dbs),
        "# HELP vigil_mongo_dbs Discovered MongoDB/FerretDB databases",
        "# TYPE vigil_mongo_dbs gauge",
        &format!("vigil_mongo_dbs {}", snapshot.mongo_dbs.len()),
        "# HELP vigil_influxdb_buckets Discovered InfluxDB buckets",
        "# TYPE vigil_influxdb_buckets gauge",
        &format!("vigil_influxdb_buckets {}", snapshot.influxdb_buckets.len()),
    ]
    .join("\n")
        + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prometheus_formatter_emits_valkey_and_mongo_gauges() {
        let snap = VigilSnapshot {
            status: "ok".to_string(),
            container_engine: Engine::Podman,
            valkey_online: true,
            valkey_dbs: 16,
            valkey_memory: "1.20M".to_string(),
            valkey_streams: 2,
            mongo_online: true,
            mongo_dbs: vec!["sentient_wealth".to_string()],
            mongo_size: "4.0MB".to_string(),
            influxdb_online: false,
            influxdb_orgs: vec![],
            influxdb_buckets: vec![],
            rabbitmq_online: false,
            rabbitmq_queue_count: 0,
            kafka_online: false,
            kafka_topics: vec![],
            errors: vec![],
        };
        let prom = format_prometheus(&snap);
        assert!(prom.contains("vigil_collector_up{collector=\"valkey\"} 1"));
        assert!(prom.contains("vigil_mongo_dbs 1"));
    }
}
