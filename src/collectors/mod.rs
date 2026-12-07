/// InfluxDB organization and bucket polling collector.
pub mod influxdb;
/// Kafka topic and message polling collector.
pub mod kafka;
/// MongoDB database, collection, and document collector.
pub mod mongodb;
/// RabbitMQ management queue and message collector.
pub mod rabbitmq;
/// Redis keyspace, memory, and stream collector.
pub mod redis;
/// Shared thread-safe telemetry snapshot state populated by collectors.
pub mod state;
