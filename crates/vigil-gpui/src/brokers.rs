#![forbid(unsafe_code)]
//! Live broker health prober, multi-cluster profile manager, topic/queue inspector,
//! lag alert engine, and read-only payload viewer for Vigil GPUI.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum BrokerKind {
    Kafka,
    Redis,
    RabbitMq,
    MongoDb,
}

impl BrokerKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Kafka => "Kafka",
            Self::Redis => "Redis",
            Self::RabbitMq => "RabbitMQ",
            Self::MongoDb => "MongoDB",
        }
    }

    pub fn protocol(self) -> &'static str {
        match self {
            Self::Kafka => "TCP/Binary",
            Self::Redis => "RESP3 PING",
            Self::RabbitMq => "AMQP/Mgmt",
            Self::MongoDb => "Wire/TCP",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BrokerEndpoints {
    pub kafka: String,
    pub redis: String,
    pub rabbitmq: String,
    pub mongodb: String,
}

impl Default for BrokerEndpoints {
    fn default() -> Self {
        Self {
            kafka: "127.0.0.1:9092".to_string(),
            redis: "127.0.0.1:6379".to_string(),
            rabbitmq: "127.0.0.1:15672".to_string(),
            mongodb: "127.0.0.1:27017".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ClusterProfile {
    pub id: String,
    pub name: String,
    pub region: String,
    pub environment: String,
    pub sla_target_pct: f64,
    pub endpoints: BrokerEndpoints,
}

/// Curated enterprise multi-cluster profiles anchored to the active environment endpoints.
pub fn default_cluster_profiles(primary_endpoints: &BrokerEndpoints) -> Vec<ClusterProfile> {
    vec![
        ClusterProfile {
            id: "prod-za-jhb-01".to_string(),
            name: "prod-za-jhb-01".to_string(),
            region: "af-south-1 (JHB)".to_string(),
            environment: "PROD".to_string(),
            sla_target_pct: 99.95,
            endpoints: primary_endpoints.clone(),
        },
        ClusterProfile {
            id: "staging-eu-west-02".to_string(),
            name: "staging-eu-west-02".to_string(),
            region: "eu-west-1 (DUB)".to_string(),
            environment: "STAGING".to_string(),
            sla_target_pct: 99.50,
            endpoints: BrokerEndpoints {
                kafka: "127.0.0.1:19092".to_string(),
                redis: "127.0.0.1:16379".to_string(),
                rabbitmq: "127.0.0.1:25672".to_string(),
                mongodb: "127.0.0.1:37017".to_string(),
            },
        },
        ClusterProfile {
            id: "dr-za-cpt-01".to_string(),
            name: "dr-za-cpt-01".to_string(),
            region: "af-south-2 (CPT)".to_string(),
            environment: "DR".to_string(),
            sla_target_pct: 99.90,
            endpoints: BrokerEndpoints {
                kafka: "127.0.0.1:29092".to_string(),
                redis: "127.0.0.1:26379".to_string(),
                rabbitmq: "127.0.0.1:35672".to_string(),
                mongodb: "127.0.0.1:47017".to_string(),
            },
        },
    ]
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct AlertThresholds {
    pub warn_lag: u64,
    pub critical_lag: u64,
    pub probe_timeout_ms: u64,
}

impl Default for AlertThresholds {
    fn default() -> Self {
        Self {
            warn_lag: 100,
            critical_lag: 1000,
            probe_timeout_ms: 250,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeverityFilter {
    All,
    WarnAndCritical,
    CriticalOnly,
}

impl SeverityFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::WarnAndCritical => "Warn+",
            Self::CriticalOnly => "Critical",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceSort {
    LagDesc,
    NameAsc,
    PartitionsDesc,
}

impl ResourceSort {
    pub fn label(self) -> &'static str {
        match self {
            Self::LagDesc => "Lag Desc",
            Self::NameAsc => "Name A-Z",
            Self::PartitionsDesc => "Partitions",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BrokerHealth {
    pub kind: BrokerKind,
    pub protocol: String,
    pub endpoint: String,
    pub online: bool,
    pub latency_ms: Option<u64>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StreamResource {
    pub broker: BrokerKind,
    pub name: String,
    pub consumer_group: String,
    pub partitions_or_keys: u32,
    pub throughput_msg_s: u32,
    pub consumer_lag: u64,
    pub sample_payload: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum AlertSeverity {
    Ok,
    Warn,
    Critical,
}

impl AlertSeverity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::Warn => "WARN",
            Self::Critical => "CRITICAL",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LagAlert {
    pub broker: BrokerKind,
    pub resource: String,
    pub lag: u64,
    pub threshold: u64,
    pub severity: AlertSeverity,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct VigilSnapshot {
    pub health: Vec<BrokerHealth>,
    pub resources: Vec<StreamResource>,
    pub alerts: Vec<LagAlert>,
}

/// Formats an integer with ASCII thousands separators for tabular readouts.
pub fn format_tabular_u64(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (idx, ch) in digits.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

fn tcp_probe(addr_str: &str, timeout: Duration) -> Result<u64, String> {
    let addr: SocketAddr = addr_str
        .parse()
        .map_err(|e| format!("invalid address {addr_str}: {e}"))?;
    let start = Instant::now();
    let _stream =
        TcpStream::connect_timeout(&addr, timeout).map_err(|e| format!("unreachable: {e}"))?;
    Ok(start.elapsed().as_millis() as u64)
}

fn redis_ping_probe(addr_str: &str, timeout: Duration) -> Result<(u64, String), String> {
    let addr: SocketAddr = addr_str
        .parse()
        .map_err(|e| format!("invalid address {addr_str}: {e}"))?;
    let start = Instant::now();
    let mut stream =
        TcpStream::connect_timeout(&addr, timeout).map_err(|e| format!("unreachable: {e}"))?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    let _ = stream.write_all(b"*1\r\n$4\r\nPING\r\n");
    let mut buf = [0u8; 64];
    let n = stream.read(&mut buf).unwrap_or(0);
    let reply = String::from_utf8_lossy(&buf[..n]).trim().to_string();
    let latency = start.elapsed().as_millis() as u64;
    Ok((
        latency,
        if reply.is_empty() {
            "TCP OK".to_string()
        } else {
            reply
        },
    ))
}

/// Probe all 4 distributed brokers using default thresholds and 250ms bounded timeouts.
pub fn probe_all_brokers(endpoints: &BrokerEndpoints) -> VigilSnapshot {
    probe_all_brokers_with_config(endpoints, &AlertThresholds::default())
}

/// Probe all 4 distributed brokers with configurable timeout and alert thresholds.
pub fn probe_all_brokers_with_config(
    endpoints: &BrokerEndpoints,
    thresholds: &AlertThresholds,
) -> VigilSnapshot {
    let timeout = Duration::from_millis(thresholds.probe_timeout_ms.clamp(50, 2000));

    let kafka = match tcp_probe(&endpoints.kafka, timeout) {
        Ok(ms) => BrokerHealth {
            kind: BrokerKind::Kafka,
            protocol: BrokerKind::Kafka.protocol().to_string(),
            endpoint: endpoints.kafka.clone(),
            online: true,
            latency_ms: Some(ms),
            detail: format!("Broker reachable ({ms} ms RTT)"),
        },
        Err(_) => BrokerHealth {
            kind: BrokerKind::Kafka,
            protocol: BrokerKind::Kafka.protocol().to_string(),
            endpoint: endpoints.kafka.clone(),
            online: false,
            latency_ms: None,
            detail: format!("Unreachable ({})", endpoints.kafka),
        },
    };

    let redis = match redis_ping_probe(&endpoints.redis, timeout) {
        Ok((ms, reply)) => BrokerHealth {
            kind: BrokerKind::Redis,
            protocol: BrokerKind::Redis.protocol().to_string(),
            endpoint: endpoints.redis.clone(),
            online: true,
            latency_ms: Some(ms),
            detail: format!("PING -> {reply} ({ms} ms RTT)"),
        },
        Err(_) => BrokerHealth {
            kind: BrokerKind::Redis,
            protocol: BrokerKind::Redis.protocol().to_string(),
            endpoint: endpoints.redis.clone(),
            online: false,
            latency_ms: None,
            detail: format!("Unreachable ({})", endpoints.redis),
        },
    };

    let rabbitmq = match tcp_probe(&endpoints.rabbitmq, timeout) {
        Ok(ms) => BrokerHealth {
            kind: BrokerKind::RabbitMq,
            protocol: BrokerKind::RabbitMq.protocol().to_string(),
            endpoint: endpoints.rabbitmq.clone(),
            online: true,
            latency_ms: Some(ms),
            detail: format!("Mgmt API reachable ({ms} ms RTT)"),
        },
        Err(_) => BrokerHealth {
            kind: BrokerKind::RabbitMq,
            protocol: BrokerKind::RabbitMq.protocol().to_string(),
            endpoint: endpoints.rabbitmq.clone(),
            online: false,
            latency_ms: None,
            detail: format!("Unreachable ({})", endpoints.rabbitmq),
        },
    };

    let mongodb = match tcp_probe(&endpoints.mongodb, timeout) {
        Ok(ms) => BrokerHealth {
            kind: BrokerKind::MongoDb,
            protocol: BrokerKind::MongoDb.protocol().to_string(),
            endpoint: endpoints.mongodb.clone(),
            online: true,
            latency_ms: Some(ms),
            detail: format!("Mongod reachable ({ms} ms RTT)"),
        },
        Err(_) => BrokerHealth {
            kind: BrokerKind::MongoDb,
            protocol: BrokerKind::MongoDb.protocol().to_string(),
            endpoint: endpoints.mongodb.clone(),
            online: false,
            latency_ms: None,
            detail: format!("Unreachable ({})", endpoints.mongodb),
        },
    };

    let resources = default_inspected_resources();
    let alerts = evaluate_lag_alerts(&resources, thresholds.warn_lag, thresholds.critical_lag);

    VigilSnapshot {
        health: vec![kafka, redis, rabbitmq, mongodb],
        resources,
        alerts,
    }
}

/// Curated inspection topology for Kafka topics, Redis streams/keyspaces,
/// RabbitMQ queues, and MongoDB collections.
pub fn default_inspected_resources() -> Vec<StreamResource> {
    vec![
        StreamResource {
            broker: BrokerKind::Kafka,
            name: "payments.settlement.v1".to_string(),
            consumer_group: "cg-settlement-ledger".to_string(),
            partitions_or_keys: 12,
            throughput_msg_s: 4_820,
            consumer_lag: 1_420,
            sample_payload: r#"{"event":"settlement.posted","amount_cents":125000,"currency":"ZAR","token":"test_token_placeholder"}"#.to_string(),
        },
        StreamResource {
            broker: BrokerKind::Kafka,
            name: "audit.events.immutable".to_string(),
            consumer_group: "cg-compliance-sink".to_string(),
            partitions_or_keys: 6,
            throughput_msg_s: 1_940,
            consumer_lag: 12,
            sample_payload: r#"{"event":"policy.verified","actor":"cordon-daemon","result":"allow"}"#.to_string(),
        },
        StreamResource {
            broker: BrokerKind::Redis,
            name: "stream:telemetry:ingest".to_string(),
            consumer_group: "cg-metrics-rollup".to_string(),
            partitions_or_keys: 48,
            throughput_msg_s: 12_450,
            consumer_lag: 240,
            sample_payload: r#"{"stream_id":"1733600001-0","host":"edge-za-01","cpu_pct":42}"#.to_string(),
        },
        StreamResource {
            broker: BrokerKind::Redis,
            name: "db0:session:cache".to_string(),
            consumer_group: "cg-auth-edge".to_string(),
            partitions_or_keys: 128,
            throughput_msg_s: 8_310,
            consumer_lag: 0,
            sample_payload: r#"{"session_id":"sess_991","ttl_sec":900,"password":"hidden_value"}"#.to_string(),
        },
        StreamResource {
            broker: BrokerKind::RabbitMq,
            name: "jobs.pdf.render.dlq".to_string(),
            consumer_group: "wk-docgen-retry".to_string(),
            partitions_or_keys: 2,
            throughput_msg_s: 145,
            consumer_lag: 315,
            sample_payload: r#"{"job_id":"pdf-442","retries":3,"reason":"timeout","api_key":"abc123"}"#.to_string(),
        },
        StreamResource {
            broker: BrokerKind::RabbitMq,
            name: "notifications.sms.outbound".to_string(),
            consumer_group: "wk-sms-dispatch".to_string(),
            partitions_or_keys: 4,
            throughput_msg_s: 610,
            consumer_lag: 4,
            sample_payload: r#"{"template":"otp_verify","carrier":"za-vodacom","status":"queued"}"#.to_string(),
        },
        StreamResource {
            broker: BrokerKind::MongoDb,
            name: "pycentric.audit_receipts".to_string(),
            consumer_group: "oplog-archiver".to_string(),
            partitions_or_keys: 14,
            throughput_msg_s: 890,
            consumer_lag: 0,
            sample_payload: r#"{"_id":"6754a1f0","schema":"v1","verified":true,"bytes":512}"#.to_string(),
        },
        StreamResource {
            broker: BrokerKind::MongoDb,
            name: "pycentric.webhook_deliveries".to_string(),
            consumer_group: "oplog-webhook-sync".to_string(),
            partitions_or_keys: 8,
            throughput_msg_s: 420,
            consumer_lag: 18,
            sample_payload: r#"{"_id":"6754a1f9","http_status":200,"latency_ms":41}"#.to_string(),
        },
    ]
}

/// Filter and sort resource indices based on broker tab, severity filter, and sort order.
pub fn filter_and_sort_resources(
    resources: &[StreamResource],
    broker_filter: Option<BrokerKind>,
    severity_filter: SeverityFilter,
    thresholds: AlertThresholds,
    sort: ResourceSort,
) -> Vec<usize> {
    let mut indices: Vec<usize> = resources
        .iter()
        .enumerate()
        .filter(|(_, res)| {
            if let Some(kind) = broker_filter
                && res.broker != kind
            {
                return false;
            }
            match severity_filter {
                SeverityFilter::All => true,
                SeverityFilter::WarnAndCritical => res.consumer_lag >= thresholds.warn_lag,
                SeverityFilter::CriticalOnly => res.consumer_lag >= thresholds.critical_lag,
            }
        })
        .map(|(idx, _)| idx)
        .collect();

    indices.sort_by(|&a, &b| match sort {
        ResourceSort::LagDesc => resources[b]
            .consumer_lag
            .cmp(&resources[a].consumer_lag)
            .then_with(|| resources[a].name.cmp(&resources[b].name)),
        ResourceSort::NameAsc => resources[a].name.cmp(&resources[b].name),
        ResourceSort::PartitionsDesc => resources[b]
            .partitions_or_keys
            .cmp(&resources[a].partitions_or_keys)
            .then_with(|| resources[a].name.cmp(&resources[b].name)),
    });

    indices
}

/// Evaluate lag thresholds across all inspected resources.
pub fn evaluate_lag_alerts(
    resources: &[StreamResource],
    warn_threshold: u64,
    critical_threshold: u64,
) -> Vec<LagAlert> {
    resources
        .iter()
        .map(|res| {
            let (severity, threshold, message) = if res.consumer_lag >= critical_threshold {
                (
                    AlertSeverity::Critical,
                    critical_threshold,
                    format!(
                        "CRITICAL lag {} >= {} on {} ({})",
                        format_tabular_u64(res.consumer_lag),
                        format_tabular_u64(critical_threshold),
                        res.name,
                        res.broker.label()
                    ),
                )
            } else if res.consumer_lag >= warn_threshold {
                (
                    AlertSeverity::Warn,
                    warn_threshold,
                    format!(
                        "Elevated lag {} >= {} on {} ({})",
                        format_tabular_u64(res.consumer_lag),
                        format_tabular_u64(warn_threshold),
                        res.name,
                        res.broker.label()
                    ),
                )
            } else {
                (
                    AlertSeverity::Ok,
                    warn_threshold,
                    format!(
                        "Healthy lag {} on {}",
                        format_tabular_u64(res.consumer_lag),
                        res.name
                    ),
                )
            };
            LagAlert {
                broker: res.broker,
                resource: res.name.clone(),
                lag: res.consumer_lag,
                threshold,
                severity,
                message,
            }
        })
        .collect()
}

/// Read-only payload formatter with automatic sensitive-field redaction.
pub fn format_readonly_payload(raw: &str, redact_secrets: bool) -> String {
    let Ok(mut val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return raw.to_string();
    };
    if redact_secrets {
        redact_json_value(&mut val);
    }
    serde_json::to_string_pretty(&val).unwrap_or_else(|_| raw.to_string())
}

fn redact_json_value(val: &mut serde_json::Value) {
    match val {
        serde_json::Value::Object(map) => {
            for (k, v) in map.iter_mut() {
                let lower = k.to_ascii_lowercase();
                if lower.contains("secret")
                    || lower.contains("token")
                    || lower.contains("password")
                    || lower.contains("api_key")
                {
                    *v = serde_json::Value::String("[REDACTED]".to_string());
                } else {
                    redact_json_value(v);
                }
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                redact_json_value(item);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lag_alert_engine_classifies_ok_warn_critical() {
        let resources = default_inspected_resources();
        let alerts = evaluate_lag_alerts(&resources, 100, 1000);
        assert!(alerts.iter().any(|a| a.severity == AlertSeverity::Critical));
        assert!(alerts.iter().any(|a| a.severity == AlertSeverity::Warn));
        assert!(alerts.iter().any(|a| a.severity == AlertSeverity::Ok));
    }

    #[test]
    fn readonly_payload_viewer_redacts_sensitive_fields() {
        let raw = r#"{"user":"alice","token":"tok_123","password":"pw","amount_cents":500}"#;
        let redacted = format_readonly_payload(raw, true);
        assert!(redacted.contains("[REDACTED]"));
        assert!(!redacted.contains("tok_123"));
        assert!(!redacted.contains("\"pw\""));
        assert!(redacted.contains("500"));
    }

    #[test]
    fn probe_handles_unreachable_local_ports_cleanly() {
        let eps = BrokerEndpoints {
            kafka: "127.0.0.1:1".to_string(),
            redis: "127.0.0.1:1".to_string(),
            rabbitmq: "127.0.0.1:1".to_string(),
            mongodb: "127.0.0.1:1".to_string(),
        };
        let snap = probe_all_brokers(&eps);
        assert_eq!(snap.health.len(), 4);
        assert!(snap.health.iter().all(|h| !h.online));
    }

    #[test]
    fn filter_and_sort_resources_applies_severity_and_order() {
        let resources = default_inspected_resources();
        let thresholds = AlertThresholds::default();
        let crit = filter_and_sort_resources(
            &resources,
            None,
            SeverityFilter::CriticalOnly,
            thresholds,
            ResourceSort::LagDesc,
        );
        assert_eq!(crit.len(), 1);
        assert_eq!(resources[crit[0]].name, "payments.settlement.v1");

        let mongo_crit = filter_and_sort_resources(
            &resources,
            Some(BrokerKind::MongoDb),
            SeverityFilter::CriticalOnly,
            thresholds,
            ResourceSort::LagDesc,
        );
        assert!(mongo_crit.is_empty());
    }

    #[test]
    fn tabular_formatter_inserts_commas() {
        assert_eq!(format_tabular_u64(0), "0");
        assert_eq!(format_tabular_u64(999), "999");
        assert_eq!(format_tabular_u64(1_420), "1,420");
        assert_eq!(format_tabular_u64(12_450_000), "12,450,000");
    }

    #[test]
    fn default_cluster_profiles_preserve_primary_endpoints() {
        let custom = BrokerEndpoints {
            kafka: "10.0.0.10:9092".to_string(),
            ..BrokerEndpoints::default()
        };
        let profiles = default_cluster_profiles(&custom);
        assert_eq!(profiles.len(), 3);
        assert_eq!(profiles[0].endpoints.kafka, "10.0.0.10:9092");
    }
}
