//! Vigil terminal observability suite for inspecting local Redis, MongoDB, Kafka, RabbitMQ, and InfluxDB instances.

/// Background telemetry collectors and shared collector state.
pub mod collectors;
/// CLI and TOML configuration parsing for Vigil endpoints.
pub mod config;
/// Container engine detection.
pub mod engine;
/// One-shot JSON snapshot and Prometheus exporter.
pub mod snapshot;
/// Ratatui terminal initialization, event loop, and view renderers.
pub mod tui;
