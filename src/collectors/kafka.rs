use crate::collectors::state::AppState;
use rskafka::client::{partition::OffsetAt, ClientBuilder};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Spawns a background Tokio task polling Kafka topics and recent messages into `state`.
pub fn start_kafka_collector(uri: String, state: Arc<Mutex<AppState>>, shutdown: Arc<AtomicBool>) {
    tokio::spawn(async move {
        loop {
            if shutdown.load(Ordering::SeqCst) {
                tracing::info!("Kafka collector shutting down gracefully");
                break;
            }
            match fetch_all(&uri, &state).await {
                Ok(_) => {
                    if let Ok(mut s) = state.lock() {
                        s.kafka_online = true;
                    }
                }
                Err(e) => {
                    tracing::error!("Kafka collector error: {:?}", e);
                    if let Ok(mut s) = state.lock() {
                        s.kafka_online = false;
                        let err_msg = format!("Kafka Error: {}", e);
                        if s.logs.is_empty() || s.logs.last() != Some(&err_msg) {
                            if s.logs.len() > 100 {
                                s.logs.remove(0);
                            }
                            s.logs.push(err_msg);
                        }
                    }
                }
            }
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(5)) => {}
                _ = async {
                    while !shutdown.load(Ordering::SeqCst) {
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                } => break,
            }
        }
    });
}

/// Execute one synchronous Kafka collection cycle against `brokers`.
pub async fn fetch_all(brokers: &str, state: &Arc<Mutex<AppState>>) -> anyhow::Result<()> {
    tracing::debug!("Kafka: connecting to brokers: {}", brokers);
    let client_builder = ClientBuilder::new(vec![brokers.to_string()]);
    let client = tokio::time::timeout(Duration::from_secs(5), client_builder.build())
        .await
        .map_err(|_| anyhow::anyhow!("Timeout building kafka client"))??;

    tracing::debug!("Kafka: listing topics...");
    let topics = tokio::time::timeout(Duration::from_secs(5), client.list_topics())
        .await
        .map_err(|_| anyhow::anyhow!("Timeout listing topics"))??;
    let mut topic_names = vec![];
    for topic in &topics {
        if !topic.name.starts_with("__") {
            // skip internal
            topic_names.push(topic.name.clone());
        }
    }

    if let Ok(mut s) = state.lock() {
        s.kafka_topics = topic_names.clone();
    }

    for topic_name in topic_names.into_iter().take(5) {
        use rskafka::client::partition::UnknownTopicHandling;
        let partition_client = tokio::time::timeout(
            Duration::from_secs(5),
            client.partition_client(&topic_name, 0, UnknownTopicHandling::Retry),
        )
        .await
        .map_err(|_| anyhow::anyhow!("Timeout creating partition client"))?;
        if let Ok(partition_client) = partition_client {
            let watermark = tokio::time::timeout(
                Duration::from_secs(5),
                partition_client.get_offset(OffsetAt::Latest),
            )
            .await
            .map_err(|_| anyhow::anyhow!("Timeout getting watermark"))?;
            if let Ok(watermark) = watermark {
                if watermark > 0 {
                    let start = if watermark > 10 { watermark - 10 } else { 0 };
                    let records = tokio::time::timeout(
                        Duration::from_secs(5),
                        partition_client.fetch_records(start, 1..100000, 10_000),
                    )
                    .await
                    .map_err(|_| anyhow::anyhow!("Timeout fetching records"))?;
                    if let Ok(records) = records {
                        let mut msgs = vec![];
                        for record_and_offset in records.0 {
                            if let Some(val) = record_and_offset.record.value {
                                msgs.push(String::from_utf8_lossy(&val).to_string());
                            }
                        }
                        if let Ok(mut s) = state.lock() {
                            s.kafka_messages.insert(topic_name.clone(), msgs);
                        }
                    }
                }
            }
        }
    }

    Ok(())
}
