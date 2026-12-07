use std::collections::HashMap;

/// Shared snapshot of monitored infrastructure services populated by background collectors.
#[derive(Default, Debug, Clone)]
pub struct AppState {
    // MongoDB
    /// Whether the MongoDB instance is reachable.
    pub mongo_online: bool,
    /// Discovered MongoDB database names.
    pub mongo_dbs: Vec<String>,
    /// Collections keyed by MongoDB database name.
    pub mongo_collections: HashMap<String, Vec<String>>,
    /// Sample JSON documents keyed by `(database, collection)`.
    pub mongo_docs: HashMap<(String, String), Vec<String>>,
    /// Human-readable total MongoDB storage size.
    pub mongo_db_size: String,

    // Redis
    /// Whether the Redis instance is reachable.
    pub redis_online: bool,
    /// Number of logical Redis databases detected.
    pub redis_dbs: usize,
    /// Sample `(key, type)` pairs keyed by Redis database index.
    pub redis_keys: HashMap<usize, Vec<(String, String)>>,
    /// Cached stringified key values keyed by `(db_index, key_name)`.
    pub redis_vals: HashMap<(usize, String), String>,
    /// Human-readable Redis memory usage summary.
    pub redis_mem: String,

    // Redis Streams
    /// Discovered Redis Stream keys.
    pub redis_streams: Vec<String>,
    /// Recent stream entries keyed by stream name.
    pub redis_stream_entries: HashMap<String, Vec<String>>,

    // Kafka
    /// Whether the Kafka broker is reachable.
    pub kafka_online: bool,
    /// Discovered Kafka topic names.
    pub kafka_topics: Vec<String>,
    /// Sample consumed messages keyed by Kafka topic name.
    pub kafka_messages: HashMap<String, Vec<String>>,

    // RabbitMQ
    /// Whether the RabbitMQ management API is reachable.
    pub rabbitmq_online: bool,
    /// Discovered `(queue_name, state_summary)` tuples.
    pub rabbitmq_queues: Vec<(String, String)>,
    /// Sample messages keyed by RabbitMQ queue name.
    pub rabbitmq_messages: HashMap<String, Vec<String>>,

    // InfluxDB
    /// Whether the InfluxDB API is reachable.
    pub influxdb_online: bool,
    /// Discovered InfluxDB organization names.
    pub influxdb_orgs: Vec<String>,
    /// Discovered InfluxDB bucket names.
    pub influxdb_buckets: Vec<String>,

    // Logs
    /// Bounded ring buffer of collector diagnostic and error log lines.
    pub logs: Vec<String>,
}
