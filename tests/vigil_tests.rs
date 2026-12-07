use clap::Parser;
use vigil::collectors::state::AppState;
use vigil::config::{AppConfig, CliArgs};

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
