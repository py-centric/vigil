# Vigil (`vigil`)

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

Layer 0 (`L0`) terminal-based observability tool built in Rust (`ratatui` + `tokio`) for inspecting local distributed system backends in real time. Includes a native GPUI desktop companion (`vigil-gpui`).

## Supported Collectors

- **Redis / Valkey**: Keyspace, memory usage, and Redis Streams inspection. Wire-compatible with Redis RESP3 protocol (BSD-3-Clause).
- **MongoDB / FerretDB**: Databases, collections, storage metrics, and sample documents. Wire-compatible with MongoDB wire protocol (Apache-2.0).
- **Kafka**: Broker health, topics, and sampled messages.
- **RabbitMQ**: Management queues and sampled messages.
- **InfluxDB**: Organizations and buckets.

## Architecture

Vigil is a single Rust crate with a `clap` CLI entrypoint (`src/main.rs`) that merges CLI flags, an optional `config.toml`, and loopback defaults (`src/config.rs`). In interactive mode it runs a `ratatui` + `crossterm` TUI (`src/tui/`) with Dashboard, Topology, Gantt, and per-backend explorer views; background `tokio` collector tasks (`src/collectors/`) poll Redis, MongoDB, Kafka (`rskafka`), RabbitMQ (management API via `reqwest`), and InfluxDB, publishing into a shared `Arc<Mutex<AppState>>`. One-shot `--snapshot` (JSON) and `--prometheus` modes reuse the same collectors via `src/snapshot.rs`. `src/engine.rs` detects a local `podman`/`docker` engine, and `crates/vigil-gpui` provides the native GPUI desktop companion configured through `VIGIL_*_ADDR` environment variables.

See [docs/architecture.md](docs/architecture.md) for diagrams, the full directory layout, dependencies, and verified ports.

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

## License

Vigil is distributed under the MIT License (SPDX: `MIT`, OSI-permissive). See [LICENSE](LICENSE) for the full text.

The GPUI companion (`crates/vigil-gpui`) builds directly on upstream Zed `gpui` + `gpui_platform` (Apache-2.0, rev `a3ce8d5e88e35697b2ba1cf9cb3c6816089b8281`) with no proprietary or GPL dependencies.

## Contributions Policy

This repository is published as open source for transparency and public use. It is **not** guaranteed to be an open-contribution project. Unsolicited pull requests and feature requests **may not be accepted** or reviewed and may be closed at the maintainer's sole discretion.

See [CONTRIBUTING.md](CONTRIBUTING.md) for details. Security issues should be reported privately via GitHub Private Vulnerability Reporting as described in [SECURITY.md](SECURITY.md).
