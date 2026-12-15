use clap::Parser;
use serde::{Deserialize, Serialize};
use std::fs;

/// Optional connection settings loaded from `config.toml`.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct AppConfig {
    /// Redis / Valkey connection URL override.
    pub redis: Option<String>,
    /// Explicit Valkey connection URL alias.
    pub valkey: Option<String>,
    /// MongoDB / FerretDB connection URI override.
    pub mongodb: Option<String>,
    /// Comma-separated Kafka broker addresses.
    pub kafka: Option<String>,
    /// RabbitMQ AMQP connection URL override.
    pub rabbitmq: Option<String>,
    /// InfluxDB base HTTP URL override.
    pub influxdb: Option<String>,
    /// InfluxDB API authentication token.
    pub influxdb_token: Option<String>,
}

/// Vigil: Terminal-based observability tool for monitoring distributed systems locally.
#[derive(Parser, Debug, Clone)]
#[command(author, version, about, long_about = None)]
pub struct CliArgs {
    /// Redis / Valkey connection URL or port
    #[arg(long, visible_alias = "valkey")]
    pub redis: Option<String>,

    /// MongoDB / FerretDB connection URL
    #[arg(long)]
    pub mongodb: Option<String>,

    /// Kafka brokers (comma separated)
    #[arg(long)]
    pub kafka: Option<String>,

    /// RabbitMQ connection URL
    #[arg(long)]
    pub rabbitmq: Option<String>,

    /// InfluxDB connection URL
    #[arg(long)]
    pub influxdb: Option<String>,

    /// InfluxDB API Token
    #[arg(long, env = "INFLUXDB_TOKEN")]
    pub influxdb_token: Option<String>,

    /// Set a trace ID to filter logs or Gantt view
    #[arg(long)]
    pub trace_id: Option<String>,

    /// Collect one bounded telemetry snapshot across endpoints and print strict JSON to stdout
    #[arg(long)]
    pub snapshot: bool,

    /// Collect one bounded telemetry snapshot and print Prometheus exposition metrics to stdout
    #[arg(long)]
    pub prometheus: bool,
}

/// Resolved runtime connection configuration merged from CLI flags, `config.toml`, and defaults.
#[derive(Debug, Clone)]
pub struct Config {
    /// Redis / Valkey connection URL.
    pub redis: String,
    /// MongoDB / FerretDB connection URI.
    pub mongodb: String,
    /// Kafka bootstrap broker list.
    pub kafka: String,
    /// RabbitMQ AMQP URI.
    pub rabbitmq: String,
    /// InfluxDB HTTP endpoint URL.
    pub influxdb: String,
    /// Optional InfluxDB API token.
    pub influxdb_token: Option<String>,
    /// Optional trace ID filter for log and Gantt inspection.
    pub trace_id: Option<String>,
    /// Print one JSON telemetry snapshot and exit.
    pub snapshot: bool,
    /// Print one Prometheus exposition snapshot and exit.
    pub prometheus: bool,
}

impl Config {
    /// Parses CLI arguments and merges optional `config.toml` and environment defaults.
    pub fn load() -> Self {
        let cli = CliArgs::parse();

        // Try reading from config.toml in current directory
        let mut toml_cfg = AppConfig::default();
        if let Ok(toml_str) = fs::read_to_string("config.toml") {
            match toml::from_str::<AppConfig>(&toml_str) {
                Ok(parsed) => toml_cfg = parsed,
                Err(e) => tracing::warn!("Failed to parse config.toml: {}", e),
            }
        }

        Self {
            redis: cli
                .redis
                .or(toml_cfg.valkey)
                .or(toml_cfg.redis)
                .unwrap_or_else(|| "redis://127.0.0.1:6379".to_string()),
            mongodb: cli
                .mongodb
                .or(toml_cfg.mongodb)
                .unwrap_or_else(|| "mongodb://127.0.0.1:27017".to_string()),
            kafka: cli
                .kafka
                .or(toml_cfg.kafka)
                .unwrap_or_else(|| "127.0.0.1:9092".to_string()),
            rabbitmq: cli
                .rabbitmq
                .or(toml_cfg.rabbitmq)
                .unwrap_or_else(|| "amqp://127.0.0.1:5672/%2f".to_string()),
            influxdb: cli
                .influxdb
                .or(toml_cfg.influxdb)
                .unwrap_or_else(|| "http://127.0.0.1:8086".to_string()),
            influxdb_token: cli
                .influxdb_token
                .or(toml_cfg.influxdb_token)
                .or_else(|| std::env::var("INFLUXDB_TOKEN").ok()),
            trace_id: cli.trace_id,
            snapshot: cli.snapshot,
            prometheus: cli.prometheus,
        }
    }
}
