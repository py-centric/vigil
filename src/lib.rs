//! Vigil terminal observability suite for inspecting local Redis, MongoDB, Kafka, RabbitMQ, and InfluxDB instances.

/// Background telemetry collectors and shared collector state.
pub mod collectors;
/// CLI and TOML configuration parsing for Vigil endpoints.
pub mod config;
/// Ratatui terminal initialization, event loop, and view renderers.
pub mod tui;
