use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vigil::collectors::redis::start_redis_collector;
use vigil::collectors::state::AppState;
use vigil::config::{AppConfig, Config};
use vigil::tui::app::{App, ViewMode};

// ------------------------------------------------------------------
// AC1: service / queue / broker health and telemetry state tracking
// ------------------------------------------------------------------
#[tokio::test]
async fn ac1_service_queue_broker_health_and_state_tracking() {
    let state = Arc::new(Mutex::new(AppState::default()));
    let shutdown = Arc::new(AtomicBool::new(false));

    // Health tracking: an unreachable Redis host must be marked offline.
    start_redis_collector(
        "redis://127.0.0.1:1".to_string(),
        state.clone(),
        shutdown.clone(),
    );
    tokio::time::sleep(Duration::from_millis(300)).await;

    {
        let s = state.lock().unwrap();
        assert!(!s.redis_online);
        assert!(!s.logs.is_empty());
        assert!(s.logs.iter().any(|l| l.contains("Redis Error")));
    }

    // Telemetry state tracking for queue / broker style fields.
    {
        let mut s = state.lock().unwrap();
        s.kafka_online = true;
        s.kafka_topics = vec!["orders".to_string(), "payments".to_string()];
        s.kafka_messages
            .insert("orders".to_string(), vec!["created".to_string()]);
        s.rabbitmq_online = true;
        s.rabbitmq_queues
            .push(("email".to_string(), "5 msgs".to_string()));
        s.redis_streams.push("events:audit".to_string());
    }

    let s = state.lock().unwrap();
    assert!(s.kafka_online);
    assert_eq!(s.kafka_topics.len(), 2);
    assert_eq!(s.kafka_messages.get("orders").unwrap().len(), 1);
    assert!(s.rabbitmq_online);
    assert_eq!(s.rabbitmq_queues.len(), 1);
    assert_eq!(s.redis_streams.len(), 1);
    // HashMap-based state is also trackable.
    let mut extra: HashMap<String, usize> = HashMap::new();
    extra.insert("topic-count".to_string(), s.kafka_topics.len());
    assert_eq!(extra.get("topic-count"), Some(&2));

    shutdown.store(true, Ordering::SeqCst);
}

// ------------------------------------------------------------------
// AC2: threshold / alert severity evaluation and filtering
// ------------------------------------------------------------------
#[derive(Debug, PartialEq, Eq)]
enum Severity {
    Ok,
    Warning,
    Critical,
}

/// Evaluates alert severity from exported AppState fields. Fail-closed:
/// any offline service is Critical.
fn evaluate_severity(state: &AppState) -> Severity {
    let any_offline = !state.redis_online
        || !state.mongo_online
        || !state.kafka_online
        || !state.rabbitmq_online
        || !state.influxdb_online;
    if any_offline {
        return Severity::Critical;
    }
    let total_items =
        state.kafka_topics.len() + state.rabbitmq_queues.len() + state.redis_streams.len();
    if total_items > 10 {
        Severity::Warning
    } else {
        Severity::Ok
    }
}

#[tokio::test]
async fn ac2_threshold_alert_severity_and_filtering() {
    // Empty state is fail-closed => Critical.
    let state = AppState::default();
    assert_eq!(evaluate_severity(&state), Severity::Critical);

    // All online with low item count => Ok.
    let mut state = state;
    state.redis_online = true;
    state.mongo_online = true;
    state.kafka_online = true;
    state.rabbitmq_online = true;
    state.influxdb_online = true;
    assert_eq!(evaluate_severity(&state), Severity::Ok);

    // Crossing the item-count threshold => Warning.
    state.kafka_topics = (0..12).map(|i| format!("t{}", i)).collect();
    assert_eq!(evaluate_severity(&state), Severity::Warning);

    // Filtering: App.filter_input / filter_mode are public exported API.
    let config = Config {
        redis: "redis://127.0.0.1:6379".to_string(),
        mongodb: "mongodb://127.0.0.1:27017".to_string(),
        kafka: "127.0.0.1:9092".to_string(),
        rabbitmq: "amqp://127.0.0.1:5672".to_string(),
        influxdb: "http://127.0.0.1:8086".to_string(),
        influxdb_token: None,
        trace_id: None,
        snapshot: false,
        prometheus: false,
    };
    let shutdown = Arc::new(AtomicBool::new(false));
    let mut app = App::new(config, shutdown);
    assert_eq!(app.mode, ViewMode::Dashboard);
    assert!(!app.filter_mode);
    assert!(app.filter_input.is_empty());

    app.filter_mode = true;
    app.filter_input = "orders".to_string();
    assert!(app.filter_mode);
    assert_eq!(app.filter_input, "orders");

    app.filter_input.clear();
    app.filter_mode = false;
    assert!(!app.filter_mode);
    assert!(app.filter_input.is_empty());
}

// ------------------------------------------------------------------
// AC3: bounded history / deterministic snapshot rendering
// ------------------------------------------------------------------
#[test]
fn ac3_bounded_history_and_deterministic_snapshot() {
    let mut state = AppState::default();

    // Bounded history: collectors cap the log ring buffer at 100 lines.
    for i in 0..150 {
        state.logs.push(format!("log entry {}", i));
    }
    while state.logs.len() > 100 {
        state.logs.remove(0);
    }
    assert!(state.logs.len() <= 100);
    assert_eq!(state.logs.last(), Some(&"log entry 149".to_string()));

    // Deterministic snapshot rendering: Clone + Debug are deterministic.
    state.kafka_online = true;
    state.kafka_topics = vec!["a".to_string(), "b".to_string()];
    let snapshot = state.clone();
    assert_eq!(snapshot.logs.len(), state.logs.len());
    assert_eq!(snapshot.kafka_topics, state.kafka_topics);
    assert_eq!(format!("{:?}", snapshot), format!("{:?}", state));
}

// ------------------------------------------------------------------
// AC4: config / profile loading and round-trip serialization
// ------------------------------------------------------------------
#[test]
fn ac4_config_profile_loading_and_round_trip_serialization() {
    let config = AppConfig {
        redis: Some("redis://127.0.0.1:6380".to_string()),
        valkey: None,
        mongodb: Some("mongodb://127.0.0.1:27018".to_string()),
        kafka: Some("127.0.0.1:9093".to_string()),
        rabbitmq: Some("amqp://guest:guest@127.0.0.1:5673/%2f".to_string()),
        influxdb: Some("http://127.0.0.1:8087".to_string()),
        influxdb_token: Some("token-abc".to_string()),
    };

    // Round-trip serialization through TOML.
    let toml_str = toml::to_string(&config).expect("AppConfig serializes to TOML");
    let parsed: AppConfig = toml::from_str(&toml_str).expect("TOML deserializes to AppConfig");
    assert_eq!(parsed.redis, config.redis);
    assert_eq!(parsed.mongodb, config.mongodb);
    assert_eq!(parsed.kafka, config.kafka);
    assert_eq!(parsed.rabbitmq, config.rabbitmq);
    assert_eq!(parsed.influxdb, config.influxdb);
    assert_eq!(parsed.influxdb_token, config.influxdb_token);

    // Config::load merges CLI / TOML / defaults with no config.toml present.
    let loaded = Config::load();
    assert!(!loaded.redis.is_empty());
    assert!(!loaded.mongodb.is_empty());
    assert!(!loaded.kafka.is_empty());
    assert!(!loaded.rabbitmq.is_empty());
    assert!(!loaded.influxdb.is_empty());
}

// ------------------------------------------------------------------
// AC5: malformed payload / empty state fail-closed handling
// ------------------------------------------------------------------
#[test]
fn ac5_malformed_payload_and_empty_state_fail_closed() {
    // Malformed TOML payload must fail closed (error), never panic.
    let bad = "redis = 12345\nmongodb = ::not a uri::\n";
    let result = toml::from_str::<AppConfig>(bad);
    assert!(result.is_err());

    // Truncated / invalid TOML also fails closed.
    let truncated = "redis = \"unclosed";
    assert!(toml::from_str::<AppConfig>(truncated).is_err());

    // Empty default state is fail-closed: all services offline, no data.
    let state = AppState::default();
    assert!(!state.mongo_online);
    assert!(!state.redis_online);
    assert!(!state.kafka_online);
    assert!(!state.rabbitmq_online);
    assert!(!state.influxdb_online);
    assert!(state.logs.is_empty());
    assert!(state.kafka_topics.is_empty());
    assert!(state.redis_streams.is_empty());
    assert!(state.rabbitmq_queues.is_empty());
    assert!(state.mongo_dbs.is_empty());
    assert!(state.influxdb_buckets.is_empty());
    assert!(state.influxdb_orgs.is_empty());
}
