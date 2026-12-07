# Vigil (`vigil`)

Layer 0 (`L0_foundations`) terminal-based observability tool built in Rust (`ratatui` + `tokio`) for inspecting local distributed system backends in real time.

## Supported Collectors

- **Redis**: Keyspace, memory usage, and Redis Streams inspection.
- **MongoDB**: Databases, collections, storage metrics, and sample documents.
- **Kafka**: Broker health, topics, and sampled messages.
- **RabbitMQ**: Management queues and sampled messages.
- **InfluxDB**: Organizations and buckets.

## Usage

```bash
# Build and run unit & integration tests offline
cargo test --offline

# Run strict clippy checks
cargo clippy --offline --all-targets -- -D warnings

# Run Vigil against local services (defaults to localhost ports)
cargo run -- --redis redis://127.0.0.1:6379 --mongodb mongodb://127.0.0.1:27017

# Validate Cordon sandbox configuration
task cordon
```

## Configuration

Vigil merges CLI flags, an optional `config.toml` in the working directory, and default loopback endpoints (`redis://127.0.0.1:6379`, `mongodb://127.0.0.1:27017`, `127.0.0.1:9092`, `amqp://guest:guest@127.0.0.1:5672/%2f`, `http://127.0.0.1:8086`). Set `INFLUXDB_TOKEN` via environment variable or `--influxdb-token`.
