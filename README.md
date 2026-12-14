# Vigil (`vigil`)

Layer 0 (`L0`) terminal-based observability tool built in Rust (`ratatui` + `tokio`) for inspecting local distributed system backends in real time. Includes a native GPUI desktop companion (`vigil-gpui`).

## Supported Collectors

- **Redis / Valkey**: Keyspace, memory usage, and Redis Streams inspection. Wire-compatible with Redis RESP3 protocol (BSD-3-Clause).
- **MongoDB / FerretDB**: Databases, collections, storage metrics, and sample documents. Wire-compatible with MongoDB wire protocol (Apache-2.0).
- **Kafka**: Broker health, topics, and sampled messages.
- **RabbitMQ**: Management queues and sampled messages.
- **InfluxDB**: Organizations and buckets.

## Usage

```bash
# Build and run unit & integration tests offline
cargo test --offline

# Run strict clippy checks
cargo clippy --offline --all-targets -- -D warnings

# Run Vigil TUI against local services (defaults to localhost ports)
cargo run -- --redis redis://127.0.0.1:6379 --mongodb mongodb://127.0.0.1:27017

# Run Vigil GPUI desktop companion
VIGIL_KAFKA_ADDR=127.0.0.1:9092 VIGIL_REDIS_ADDR=127.0.0.1:6379 VIGIL_RABBITMQ_ADDR=127.0.0.1:15672 VIGIL_MONGO_ADDR=127.0.0.1:27017 cargo run --package vigil-gpui

# Validate Cordon sandbox configuration
task cordon
```

## Configuration

Vigil merges CLI flags, an optional `config.toml` in the working directory, and default loopback endpoints (`redis://127.0.0.1:6379`, `mongodb://127.0.0.1:27017`, `127.0.0.1:9092`, `amqp://guest:guest@127.0.0.1:5672/%2f`, `http://127.0.0.1:8086`). Set `INFLUXDB_TOKEN` via environment variable or `--influxdb-token`.

## Licensing

Vigil is distributed under the MIT License (OSI-permissive). The GPUI companion (`crates/vigil-gpui`) builds directly on upstream Zed `gpui` + `gpui_platform` (Apache-2.0, rev `a3ce8d5e88e35697b2ba1cf9cb3c6816089b8281`) with no proprietary or GPL dependencies.
