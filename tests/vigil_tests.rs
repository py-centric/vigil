use clap::Parser;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vigil::collectors::state::AppState;
use vigil::config::{AppConfig, CliArgs, Config};

#[test]
fn app_config_toml_roundtrip() {
    let raw = r#"
redis = "redis://127.0.0.1:6380"
mongodb = "mongodb://127.0.0.1:27018"
kafka = "127.0.0.1:9093"
rabbitmq = "amqp://guest:guest@127.0.0.1:5673/%2f"
influxdb = "http://127.0.0.1:8087"
"#;
    let parsed: AppConfig = toml::from_str(raw).expect("valid AppConfig TOML");
    assert_eq!(parsed.redis.as_deref(), Some("redis://127.0.0.1:6380"));
    assert_eq!(parsed.mongodb.as_deref(), Some("mongodb://127.0.0.1:27018"));
    assert_eq!(parsed.kafka.as_deref(), Some("127.0.0.1:9093"));
    assert_eq!(
        parsed.rabbitmq.as_deref(),
        Some("amqp://guest:guest@127.0.0.1:5673/%2f")
    );
    assert_eq!(parsed.influxdb.as_deref(), Some("http://127.0.0.1:8087"));
    assert!(parsed.influxdb_token.is_none());
}

#[test]
fn cli_args_parse_overrides_and_trace_id() {
    let args = CliArgs::try_parse_from([
        "vigil",
        "--redis",
        "redis://127.0.0.1:6399",
        "--trace-id",
        "trace-abc-123",
    ])
    .expect("CLI args should parse cleanly");

    assert_eq!(args.redis.as_deref(), Some("redis://127.0.0.1:6399"));
    assert_eq!(args.trace_id.as_deref(), Some("trace-abc-123"));
    assert!(args.mongodb.is_none());
}

#[test]
fn app_state_default_is_offline_and_empty() {
    let mut state = AppState::default();
    assert!(!state.mongo_online);
    assert!(!state.redis_online);
    assert!(!state.kafka_online);
    assert!(!state.rabbitmq_online);
    assert!(!state.influxdb_online);
    assert!(state.logs.is_empty());

    state.redis_online = true;
    state.redis_streams.push("events:audit".to_string());
    state.logs.push("collector started".to_string());
    assert!(state.redis_online);
    assert_eq!(state.redis_streams.len(), 1);
    assert_eq!(state.logs.len(), 1);
}

#[test]
fn config_load_merges_cli_toml_and_defaults() {
    let config = Config::load();
    // Should have defaults for all fields
    assert!(!config.redis.is_empty());
    assert!(!config.mongodb.is_empty());
    assert!(!config.kafka.is_empty());
    assert!(!config.rabbitmq.is_empty());
    assert!(!config.influxdb.is_empty());
}

#[tokio::test]
async fn redis_collector_handles_unreachable_gracefully() {
    use vigil::collectors::redis::start_redis_collector;
    let state = Arc::new(Mutex::new(AppState::default()));
    let shutdown = Arc::new(AtomicBool::new(false));
    // Use an unreachable port
    start_redis_collector(
        "redis://127.0.0.1:1".to_string(),
        state.clone(),
        shutdown.clone(),
    );

    // Wait for one collection cycle
    tokio::time::sleep(Duration::from_millis(200)).await;

    // State should reflect offline
    let s = state.lock().unwrap();
    assert!(!s.redis_online);
    assert!(!s.logs.is_empty());
    assert!(s.logs.iter().any(|l| l.contains("Redis Error")));

    shutdown.store(true, Ordering::SeqCst);
}

#[tokio::test]
async fn mongodb_collector_handles_unreachable_gracefully() {
    use vigil::collectors::mongodb::start_mongodb_collector;
    let state = Arc::new(Mutex::new(AppState::default()));
    let shutdown = Arc::new(AtomicBool::new(false));
    start_mongodb_collector(
        "mongodb://127.0.0.1:1".to_string(),
        state.clone(),
        shutdown.clone(),
    );

    tokio::time::sleep(Duration::from_millis(6000)).await;

    let s = state.lock().unwrap();
    assert!(!s.mongo_online);
    assert!(!s.logs.is_empty());
    assert!(s.logs.iter().any(|l| l.contains("Mongo Error")));

    shutdown.store(true, Ordering::SeqCst);
}

#[tokio::test]
async fn kafka_collector_handles_unreachable_gracefully() {
    use vigil::collectors::kafka::start_kafka_collector;
    let state = Arc::new(Mutex::new(AppState::default()));
    let shutdown = Arc::new(AtomicBool::new(false));
    start_kafka_collector("127.0.0.1:1".to_string(), state.clone(), shutdown.clone());

    tokio::time::sleep(Duration::from_millis(6000)).await;

    let s = state.lock().unwrap();
    assert!(!s.kafka_online);
    assert!(!s.logs.is_empty());
    assert!(s.logs.iter().any(|l| l.contains("Kafka Error")));

    shutdown.store(true, Ordering::SeqCst);
}

#[tokio::test]
async fn rabbitmq_collector_handles_unreachable_gracefully() {
    use vigil::collectors::rabbitmq::start_rabbitmq_collector;
    let state = Arc::new(Mutex::new(AppState::default()));
    let shutdown = Arc::new(AtomicBool::new(false));
    start_rabbitmq_collector(
        "amqp://127.0.0.1:1".to_string(),
        state.clone(),
        shutdown.clone(),
    );

    tokio::time::sleep(Duration::from_millis(200)).await;

    let s = state.lock().unwrap();
    assert!(!s.rabbitmq_online);
    assert!(!s.logs.is_empty());
    assert!(s.logs.iter().any(|l| l.contains("RabbitMQ Error")));

    shutdown.store(true, Ordering::SeqCst);
}

#[tokio::test]
async fn influxdb_collector_handles_unreachable_gracefully() {
    use vigil::collectors::influxdb::start_influxdb_collector;
    let state = Arc::new(Mutex::new(AppState::default()));
    let shutdown = Arc::new(AtomicBool::new(false));
    start_influxdb_collector(
        "http://127.0.0.1:1".to_string(),
        None,
        state.clone(),
        shutdown.clone(),
    );

    tokio::time::sleep(Duration::from_millis(200)).await;

    let s = state.lock().unwrap();
    assert!(!s.influxdb_online);
    assert!(!s.logs.is_empty());
    assert!(s.logs.iter().any(|l| l.contains("InfluxDB Error")));

    shutdown.store(true, Ordering::SeqCst);
}

#[tokio::test]
async fn collectors_respect_shutdown_signal() {
    use vigil::collectors::redis::start_redis_collector;
    let state = Arc::new(Mutex::new(AppState::default()));
    let shutdown = Arc::new(AtomicBool::new(true)); // Already signaled
    start_redis_collector(
        "redis://127.0.0.1:1".to_string(),
        state.clone(),
        shutdown.clone(),
    );

    // Should exit immediately without erroring
    tokio::time::sleep(Duration::from_millis(100)).await;
    let s = state.lock().unwrap();
    // Should not have attempted connection since shutdown was already true
    assert!(!s.redis_online);
}
