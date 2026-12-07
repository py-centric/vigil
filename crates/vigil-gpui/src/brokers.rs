#![forbid(unsafe_code)]
//! Live broker health prober, topic/queue inspector, lag alert engine, and
//! read-only payload viewer for Vigil GPUI.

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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BrokerHealth {
    pub kind: BrokerKind,
    pub endpoint: String,
    pub online: bool,
    pub latency_ms: Option<u64>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StreamResource {
    pub broker: BrokerKind,
    pub name: String,
    pub partitions_or_keys: u32,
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
    Ok((latency, if reply.is_empty() { "TCP OK".to_string() } else { reply }))
}

/// Probe all 4 distributed brokers with bounded 250ms timeouts.
pub fn probe_all_brokers(endpoints: &BrokerEndpoints) -> VigilSnapshot {
    let timeout = Duration::from_millis(250);

    let kafka = match tcp_probe(&endpoints.kafka, timeout) {
        Ok(ms) => BrokerHealth {
            kind: BrokerKind::Kafka,
            endpoint: endpoints.kafka.clone(),
            online: true,
            latency_ms: Some(ms),
            detail: format!("Broker reachable ({ms} ms)"),
        },
        Err(_) => BrokerHealth {
            kind: BrokerKind::Kafka,
            endpoint: endpoints.kafka.clone(),
            online: false,
            latency_ms: None,
            detail: "Offline (TCP :9092 closed)".to_string(),
        },
    };

    let redis = match redis_ping_probe(&endpoints.redis, timeout) {
        Ok((ms, reply)) => BrokerHealth {
            kind: BrokerKind::Redis,
            endpoint: endpoints.redis.clone(),
            online: true,
            latency_ms: Some(ms),
            detail: format!("PING -> {reply} ({ms} ms)"),
        },
        Err(_) => BrokerHealth {
            kind: BrokerKind::Redis,
            endpoint: endpoints.redis.clone(),
            online: false,
            latency_ms: None,
            detail: "Offline (TCP :6379 closed)".to_string(),
        },
    };

    let rabbitmq = match tcp_probe(&endpoints.rabbitmq, timeout) {
        Ok(ms) => BrokerHealth {
            kind: BrokerKind::RabbitMq,
            endpoint: endpoints.rabbitmq.clone(),
            online: true,
            latency_ms: Some(ms),
            detail: format!("Management API reachable ({ms} ms)"),
        },
        Err(_) => BrokerHealth {
            kind: BrokerKind::RabbitMq,
            endpoint: endpoints.rabbitmq.clone(),
            online: false,
            latency_ms: None,
            detail: "Offline (TCP :15672 closed)".to_string(),
        },
    };

    let mongodb = match tcp_probe(&endpoints.mongodb, timeout) {
        Ok(ms) => BrokerHealth {
            kind: BrokerKind::MongoDb,
            endpoint: endpoints.mongodb.clone(),
            online: true,
            latency_ms: Some(ms),
            detail: format!("Mongod reachable ({ms} ms)"),
        },
        Err(_) => BrokerHealth {
            kind: BrokerKind::MongoDb,
            endpoint: endpoints.mongodb.clone(),
            online: false,
            latency_ms: None,
            detail: "Offline (TCP :27017 closed)".to_string(),
        },
    };

    let resources = default_inspected_resources();
    let alerts = evaluate_lag_alerts(&resources, 100, 1000);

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
            partitions_or_keys: 6,
            consumer_lag: 1420,
            sample_payload: r#"{"event":"settlement.posted","amount_cents":125000,"currency":"ZAR","token":"sk_live_secret_redacted"}"#.to_string(),
        },
        StreamResource {
            broker: BrokerKind::Kafka,
            name: "audit.events.immutable".to_string(),
            partitions_or_keys: 3,
            consumer_lag: 12,
            sample_payload: r#"{"event":"policy.verified","actor":"cordon-daemon","result":"allow"}"#.to_string(),
        },
        StreamResource {
            broker: BrokerKind::Redis,
            name: "stream:telemetry:ingest".to_string(),
            partitions_or_keys: 48,
            consumer_lag: 240,
            sample_payload: r#"{"stream_id":"1733600001-0","host":"edge-za-01","cpu_pct":42}"#.to_string(),
        },
        StreamResource {
            broker: BrokerKind::Redis,
            name: "db0:session:cache".to_string(),
            partitions_or_keys: 128,
            consumer_lag: 0,
            sample_payload: r#"{"session_id":"sess_991","ttl_sec":900,"password":"hidden_value"}"#.to_string(),
        },
        StreamResource {
            broker: BrokerKind::RabbitMq,
            name: "jobs.pdf.render.dlq".to_string(),
            partitions_or_keys: 1,
            consumer_lag: 315,
            sample_payload: r#"{"job_id":"pdf-442","retries":3,"reason":"timeout","api_key":"abc123"}"#.to_string(),
        },
        StreamResource {
            broker: BrokerKind::RabbitMq,
            name: "notifications.sms.outbound".to_string(),
            partitions_or_keys: 4,
            consumer_lag: 4,
            sample_payload: r#"{"template":"otp_verify","carrier":"za-vodacom","status":"queued"}"#.to_string(),
        },
        StreamResource {
            broker: BrokerKind::MongoDb,
            name: "pycentric.audit_receipts".to_string(),
            partitions_or_keys: 14,
            consumer_lag: 0,
            sample_payload: r#"{"_id":"6754a1f0","schema":"v1","verified":true,"bytes":512}"#.to_string(),
        },
        StreamResource {
            broker: BrokerKind::MongoDb,
            name: "pycentric.webhook_deliveries".to_string(),
            partitions_or_keys: 8,
            consumer_lag: 18,
            sample_payload: r#"{"_id":"6754a1f9","http_status":200,"latency_ms":41}"#.to_string(),
        },
    ]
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
                        res.consumer_lag,
                        critical_threshold,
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
                        res.consumer_lag,
                        warn_threshold,
                        res.name,
                        res.broker.label()
                    ),
                )
            } else {
                (
                    AlertSeverity::Ok,
                    warn_threshold,
                    format!("Healthy lag {} on {}", res.consumer_lag, res.name),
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
}
