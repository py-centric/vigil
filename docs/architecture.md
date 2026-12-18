# Vigil Architecture

Vigil is a Layer 0 (`L0`) terminal-based observability tool written in Rust. It inspects local distributed system backends (Redis/Valkey, MongoDB/FerretDB, Kafka, RabbitMQ, InfluxDB) in real time through a `ratatui` + `crossterm` TUI driven by a `tokio` async runtime, with a native GPUI desktop companion in `crates/vigil-gpui`. One-shot `--snapshot` (JSON) and `--prometheus` (exposition text) modes reuse the same collector logic for scripting and scraping.

- Project: `vigil` v1.0.0, layer `L0`, engagement tier `internal`, license posture `osi-permissive` (MIT), declared in `pc.toml` and `Cargo.toml`.
- Surfaces: CLI (`clap`), TUI (`ratatui`), GUI (`gpui` via `crates/vigil-gpui`). No MCP surface.

## System Overview

The binary entrypoint `src/main.rs` loads merged configuration (`src/config.rs`), then either emits a one-shot snapshot (`src/snapshot.rs`) or starts the interactive TUI (`src/tui/`). Background collector tasks in `src/collectors/` poll each backend and publish into a shared `Arc<Mutex<AppState>>` (`src/collectors/state.rs`) that the TUI renders. `src/engine.rs` probes for a local container engine (`podman` first, then `docker`) via `--version` CLI probes. The GPUI companion crate consumes the same backends through `VIGIL_*_ADDR` environment variables.

```mermaid
flowchart TD
    USER["User terminal / desktop"] --> BIN["vigil binary (src/main.rs, clap CLI)"]
    BIN --> CFG["Config merge (src/config.rs): CLI flags + config.toml + loopback defaults"]
    CFG --> SNAP["One-shot modes (src/snapshot.rs): --snapshot JSON / --prometheus text"]
    CFG --> APP["TUI App (src/tui/app.rs, ratatui + crossterm)"]
    APP --> VIEWS["Views (src/tui/views.rs): Dashboard, Topology, Gantt, explorers"]
    APP --> STATE["Shared AppState (src/collectors/state.rs, Arc<Mutex>)"]
    ENGINE["Container engine detection (src/engine.rs): podman / docker"] --> STATE

    subgraph COLLECTORS ["src/collectors (tokio background tasks)"]
        RC["redis.rs"]
        MC["mongodb.rs"]
        KC["kafka.rs (rskafka)"]
        QC["rabbitmq.rs (reqwest management API)"]
        IC["influxdb.rs (reqwest)"]
    end

    APP --> RC
    APP --> MC
    APP --> KC
    APP --> QC
    APP --> IC
    RC --> STATE
    MC --> STATE
    KC --> STATE
    QC --> STATE
    IC --> STATE

    RC --> REDIS["Redis / Valkey :6379 :6380 :6399 :16379"]
    MC --> MONGO["MongoDB / FerretDB (mongodb://127.0.0.1:27017)"]
    KC --> KAFKA["Kafka brokers :9092 :9093"]
    QC --> RABBIT["RabbitMQ AMQP :5672 :5673 / management :15672"]
    IC --> INFLUX["InfluxDB HTTP :8086 :8087"]

    GPUI["vigil-gpui desktop companion (crates/vigil-gpui)"] --> REDIS
    GPUI --> MONGO
    GPUI --> KAFKA
    GPUI --> RABBIT

    SNAP --> REDIS
    SNAP --> MONGO
    SNAP --> KAFKA
    SNAP --> RABBIT
    SNAP --> INFLUX

    BIN --> LOG["Non-blocking file logs: /tmp/vigil/vigil_*.log (tracing-appender)"]
```

Verified local ports: `5672`, `5673`, `6379`, `6380`, `6399`, `8080`, `8086`, `8087`, `9092`, `9093`, `15672`, `16379`. Port `8080` is a verified local HTTP service endpoint in the sandbox topology; the default collector endpoints are the loopback addresses listed under Configuration below.

## Runtime Flow

Startup parses configuration, branches into one-shot or interactive mode, spawns one collector task per backend, and renders from shared state until SIGINT/SIGTERM triggers graceful shutdown and terminal restore.

```mermaid
sequenceDiagram
    participant U as "User"
    participant M as "src/main.rs"
    participant C as "src/config.rs"
    participant S as "src/snapshot.rs"
    participant A as "src/tui/app.rs"
    participant COL as "src/collectors/*.rs"
    participant B as "Backends (Redis, MongoDB, Kafka, RabbitMQ, InfluxDB)"

    U->>M: cargo run -- --redis redis://127.0.0.1:6379 ...
    M->>C: Config::load()
    C-->>M: merged config (CLI flags + config.toml + defaults)

    alt --snapshot or --prometheus
        M->>S: collect_snapshot(&config).await
        S->>B: one-shot queries per backend
        B-->>S: metrics / metadata
        S-->>M: snapshot struct
        M-->>U: pretty JSON or Prometheus text on stdout, exit
    else interactive TUI
        M->>M: setup_logging() -> /tmp/vigil/vigil_YYYYMMDD_HHMMSS.log
        M->>M: spawn SIGINT / SIGTERM handlers (AtomicBool shutdown)
        M->>A: tui::init(), App::new(config, shutdown)
        A->>COL: start_redis_collector / start_mongodb_collector / start_kafka_collector / ...
        loop poll cycle
            COL->>B: INFO, listDatabases, broker/topic metadata, management API, health/buckets
            B-->>COL: keyspace, streams, documents, messages, queues, buckets
            COL->>A: lock_state() and update Arc<Mutex<AppState>>
            A->>A: render active view via src/tui/views.rs
            U->>A: keyboard / mouse events (crossterm): tabs, filters, cursors
        end
        U->>M: Ctrl-C (SIGINT) or SIGTERM
        M->>A: shutdown flag set (Ordering::SeqCst)
        A-->>M: event loop exits
        M->>M: tui::restore()
        M-->>U: clean terminal, exit
    end
```

TUI views (`VIEW_TITLES` in `src/tui/app.rs`): Dashboard, Topology, Gantt, Redis, Redis Streams, MongoDB, Kafka, RabbitMQ. Explorer views keep per-pane selection cursors (`ViewStates`), support substring filtering, mouse hit-testing against rendered panel rects, and an expandable MongoDB JSON document overlay.

## Directory Structure

```text
vigil/
├── Cargo.toml                  # vigil crate manifest (MIT, deps below)
├── Cargo.lock
├── pc.toml                     # PyCentric project metadata (L0, internal, osi-permissive)
├── sut.yaml                    # system-under-test definition
├── Taskfile.yml                # task runner (incl. `task cordon` sandbox validation)
├── tea.db                      # TEA test evidence database
├── src/
│   ├── main.rs                 # binary entrypoint: config, signals, logging, TUI bootstrap
│   ├── lib.rs                  # library root
│   ├── config.rs               # CLI + TOML + default endpoint merging
│   ├── engine.rs               # podman/docker container engine detection
│   ├── snapshot.rs             # one-shot snapshot collection, JSON + Prometheus formatting
│   ├── collectors/
│   │   ├── mod.rs
│   │   ├── state.rs            # shared AppState behind Arc<Mutex>
│   │   ├── redis.rs            # Redis/Valkey keyspace, memory, Streams (RESP3)
│   │   ├── mongodb.rs          # MongoDB/FerretDB databases, collections, sample docs
│   │   ├── kafka.rs            # broker health, topics, sampled messages (rskafka)
│   │   ├── rabbitmq.rs         # management queues and sampled messages
│   │   └── influxdb.rs         # organizations and buckets
│   └── tui/
│       ├── mod.rs              # terminal init/restore
│       ├── app.rs              # App controller, ViewMode, event loop, collector spawning
│       └── views.rs            # ratatui rendering for all tabs
├── crates/
│   └── vigil-gpui/             # native GPUI desktop companion (own Cargo.toml/Cargo.lock)
│       ├── src/
│       └── tests/
├── tests/
│   ├── vigil_tests.rs
│   ├── use_case_scenarios.rs
│   ├── ga_e2e.tea              # GA end-to-end TEA scenario
│   └── tea/smoke.tea           # TEA smoke scenario
├── loadtests/
│   └── smoke_sla.yaml          # smoke SLA load test definition
├── deploy/
│   └── Containerfile           # container image build
├── docs/
│   └── ga-evidence/            # showcase.html, tea_report.txt, narrated walkthrough
│       └── screenshots/        # (mp4/webm/srt/vtt), screenshots
├── CHANGELOG.md
├── CODE_OF_CONDUCT.md
├── CONTRIBUTING.md
├── SECURITY.md
├── LICENSE                     # MIT
└── README.md
```

## Dependencies & Surfaces

### Cargo dependencies (root `Cargo.toml`)

| Dependency | Role |
|---|---|
| `ratatui`, `crossterm` | TUI rendering and terminal event handling |
| `tokio`, `futures` | async runtime, collector tasks, signal handling |
| `redis` | Redis/Valkey client (RESP3 wire-compatible, BSD-3-Clause backend) |
| `mongodb` | MongoDB/FerretDB client (Apache-2.0 wire-compatible backend) |
| `rskafka` | Kafka broker/topic/message client |
| `reqwest` | HTTP client for RabbitMQ management API and InfluxDB |
| `clap` | CLI flag parsing |
| `toml`, `serde`, `serde_json` | `config.toml` parsing and snapshot JSON serialization |
| `tracing`, `tracing-subscriber`, `tracing-appender` | non-blocking file logging to `/tmp/vigil/` |
| `chrono` | timestamped log filenames and time formatting |
| `anyhow`, `thiserror` | error handling |

The `crates/vigil-gpui` companion builds directly on upstream Zed `gpui` + `gpui_platform` (Apache-2.0, rev `a3ce8d5e88e35697b2ba1cf9cb3c6816089b8281`) with no proprietary or GPL dependencies.

### PyCentric surfaces (`pc.toml`)

| Surface | Status | Target |
|---|---|---|
| CLI | required | `rust-clap` |
| TUI | required | `rust-ratatui` |
| UI | required | `rust-gpui` (`crates/vigil-gpui`) |
| MCP | none | none |

### Configuration & endpoints

Config precedence: CLI flags > optional `config.toml` in the working directory > loopback defaults:

- Redis: `redis://127.0.0.1:6379`
- MongoDB: `mongodb://127.0.0.1:27017`
- Kafka: `127.0.0.1:9092`
- RabbitMQ: `amqp://guest:guest@127.0.0.1:5672/%2f` (management API on `15672`)
- InfluxDB: `http://127.0.0.1:8086` (token via `INFLUXDB_TOKEN` env var or `--influxdb-token`)

Verified sandbox ports: Redis-family `6379`, `6380`, `6399`, `16379`; RabbitMQ `5672`, `5673` (AMQP) and `15672` (management); Kafka `9092`, `9093`; InfluxDB `8086`, `8087`; local HTTP endpoint `8080`.

The GPUI companion reads endpoints from environment variables: `VIGIL_REDIS_ADDR`, `VIGIL_MONGO_ADDR`, `VIGIL_KAFKA_ADDR`, `VIGIL_RABBITMQ_ADDR`.

### Deployment, testing & evidence

- `deploy/Containerfile`: container image build for sandboxed runs; `src/engine.rs` detects `podman` or `docker` at runtime.
- `Taskfile.yml`: task automation, including `task cordon` to validate the Cordon sandbox configuration.
- Offline verification: `cargo test --offline` and `cargo clippy --offline --all-targets -- -D warnings`.
- TEA scenarios: `tests/tea/smoke.tea`, `tests/ga_e2e.tea`; results tracked in `tea.db` and `docs/ga-evidence/tea_report.txt`.
- Load testing: `loadtests/smoke_sla.yaml` (smoke SLA).
- GA evidence: `docs/ga-evidence/showcase.html`, narrated walkthrough (`walkthrough_narrated.mp4` with `.srt`/`.vtt` captions, `walkthrough_raw.webm`), and `docs/ga-evidence/screenshots/`.
