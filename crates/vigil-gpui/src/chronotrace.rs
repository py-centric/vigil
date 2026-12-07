#![forbid(unsafe_code)]
//! ChronoTrace collapsed-stack (`.folded`) parser, FlameGraph frame aggregator,
//! and timeline telemetry model for `vigil-gpui`.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Classification of a frame's CPU hotness percentage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HotnessTier {
    Cool,
    Warm,
    Hot,
    Critical,
}

impl HotnessTier {
    /// Classifies hotness from total CPU percentage (`0.0..=100.0`).
    pub fn from_pct(pct: f64) -> Self {
        if pct >= 40.0 {
            Self::Critical
        } else if pct >= 20.0 {
            Self::Hot
        } else if pct >= 8.0 {
            Self::Warm
        } else {
            Self::Cool
        }
    }

    /// Short uppercase display badge for UI rendering.
    pub fn label(self) -> &'static str {
        match self {
            Self::Cool => "COOL",
            Self::Warm => "WARM",
            Self::Hot => "HOT",
            Self::Critical => "CRIT",
        }
    }
}

/// A single parsed collapsed-stack sample (`frame_a;frame_b;leaf weight_us`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoldedStackSample {
    pub frames: Vec<String>,
    pub weight_us: u64,
}

/// Aggregated FlameGraph frame metrics across all collapsed-stack samples.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlameFrame {
    pub name: String,
    pub depth: usize,
    pub self_us: u64,
    pub total_us: u64,
    pub self_pct: f64,
    pub total_pct: f64,
    pub alloc_bytes: u64,
    pub sample_count: u64,
    pub hotness: HotnessTier,
}

/// A single time-bucketed telemetry point for the Timeline Telemetry strip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelinePoint {
    pub bucket_label: String,
    pub cpu_us: u64,
    pub alloc_bytes: u64,
    pub hotspot_fn: String,
}

/// Complete ChronoTrace profiling snapshot rendered by the `vigil-gpui` panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChronoTraceSnapshot {
    pub source_label: String,
    pub total_samples_us: u64,
    pub total_alloc_bytes: u64,
    pub frames: Vec<FlameFrame>,
    pub hotspots: Vec<FlameFrame>,
    pub timeline: Vec<TimelinePoint>,
}

/// Parses Brendan Gregg collapsed-stack (`.folded`) lines into samples.
///
/// Blank lines, `#` comment lines, and malformed entries are skipped safely.
pub fn parse_folded_stacks(input: &str) -> Vec<FoldedStackSample> {
    let mut samples = Vec::new();
    for raw_line in input.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((stack_part, weight_part)) = line.rsplit_once(' ') else {
            continue;
        };
        let Ok(weight_us) = weight_part.trim().parse::<u64>() else {
            continue;
        };
        if weight_us == 0 {
            continue;
        }
        let frames: Vec<String> = stack_part
            .split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();
        if !frames.is_empty() {
            samples.push(FoldedStackSample { frames, weight_us });
        }
    }
    samples
}

#[derive(Default)]
struct FrameAccumulator {
    min_depth: usize,
    seen_depth: bool,
    self_us: u64,
    total_us: u64,
    sample_count: u64,
}

/// Aggregates collapsed-stack samples into `FlameFrame` entries with self-time,
/// total-time, percentage hotness, and optional per-function memory allocations.
pub fn aggregate_flame_frames(
    samples: &[FoldedStackSample],
    alloc_map: &BTreeMap<String, u64>,
) -> Vec<FlameFrame> {
    let total_weight_us: u64 = samples
        .iter()
        .fold(0u64, |acc, s| acc.saturating_add(s.weight_us));
    if total_weight_us == 0 {
        return Vec::new();
    }

    let mut table: BTreeMap<String, FrameAccumulator> = BTreeMap::new();
    for sample in samples {
        let mut seen_in_stack = BTreeSet::new();
        for (depth, frame_name) in sample.frames.iter().enumerate() {
            let entry = table.entry(frame_name.clone()).or_default();
            if !entry.seen_depth || depth < entry.min_depth {
                entry.min_depth = depth;
                entry.seen_depth = true;
            }
            if seen_in_stack.insert(frame_name.as_str()) {
                entry.total_us = entry.total_us.saturating_add(sample.weight_us);
                entry.sample_count = entry.sample_count.saturating_add(1);
            }
        }
        if let Some(leaf) = sample.frames.last() {
            let entry = table.entry(leaf.clone()).or_default();
            entry.self_us = entry.self_us.saturating_add(sample.weight_us);
        }
    }

    let denom = total_weight_us as f64;
    let mut frames: Vec<FlameFrame> = table
        .into_iter()
        .map(|(name, acc)| {
            let self_pct = (acc.self_us as f64 / denom) * 100.0;
            let total_pct = (acc.total_us as f64 / denom) * 100.0;
            let alloc_bytes = alloc_map.get(&name).copied().unwrap_or(0);
            FlameFrame {
                name,
                depth: acc.min_depth,
                self_us: acc.self_us,
                total_us: acc.total_us,
                self_pct,
                total_pct,
                alloc_bytes,
                sample_count: acc.sample_count,
                hotness: HotnessTier::from_pct(total_pct),
            }
        })
        .collect();

    frames.sort_by(|a, b| {
        b.total_us
            .cmp(&a.total_us)
            .then_with(|| b.self_us.cmp(&a.self_us))
            .then_with(|| a.name.cmp(&b.name))
    });
    frames
}

impl ChronoTraceSnapshot {
    /// Builds a complete snapshot from `.folded` text, optional allocation map,
    /// and timeline telemetry points.
    pub fn from_folded(
        folded_text: &str,
        alloc_map: &BTreeMap<String, u64>,
        timeline: Vec<TimelinePoint>,
        source_label: impl Into<String>,
    ) -> Self {
        let samples = parse_folded_stacks(folded_text);
        let total_samples_us = samples
            .iter()
            .fold(0u64, |acc, s| acc.saturating_add(s.weight_us));
        let frames = aggregate_flame_frames(&samples, alloc_map);
        let total_alloc_bytes = frames
            .iter()
            .fold(0u64, |acc, f| acc.saturating_add(f.alloc_bytes));

        let mut hotspots = frames.clone();
        hotspots.sort_by(|a, b| {
            b.self_us
                .cmp(&a.self_us)
                .then_with(|| b.alloc_bytes.cmp(&a.alloc_bytes))
                .then_with(|| a.name.cmp(&b.name))
        });

        Self {
            source_label: source_label.into(),
            total_samples_us,
            total_alloc_bytes,
            frames,
            hotspots,
            timeline,
        }
    }

    /// Loads a `.folded` capture from `VIGIL_CHRONOTRACE_FOLDED` if set and readable,
    /// otherwise returns a deterministic built-in Vigil telemetry capture.
    pub fn load_from_env_or_default() -> Self {
        if let Ok(path) = std::env::var("VIGIL_CHRONOTRACE_FOLDED")
            && let Ok(contents) = std::fs::read_to_string(&path)
        {
            let alloc_map = BTreeMap::new();
            let snap = Self::from_folded(&contents, &alloc_map, Vec::new(), format!("file:{path}"));
            if !snap.frames.is_empty() {
                return snap;
            }
        }
        Self::default_sample()
    }

    /// Deterministic sample capture representing Vigil broker polling and GPUI rendering.
    pub fn default_sample() -> Self {
        let folded = "\
vigil::engine::poll_cycle;kafka::fetch_batch;kafka::decode_record_batch 4200
vigil::engine::poll_cycle;kafka::fetch_batch;zstd::decompress_frame 1850
vigil::engine::poll_cycle;redis::scan_keys;resp3::parse_bulk_string 1600
vigil::engine::poll_cycle;rabbitmq::poll_queue;amqp::decode_delivery 1250
vigil::engine::poll_cycle;mongodb::watch_oplog;bson::decode_document 980
vigil_gpui::render;ui::render_resource_list;gpui::layout_flexbox 620
";
        let mut alloc_map = BTreeMap::new();
        alloc_map.insert("kafka::decode_record_batch".to_string(), 524_288);
        alloc_map.insert("zstd::decompress_frame".to_string(), 393_216);
        alloc_map.insert("resp3::parse_bulk_string".to_string(), 131_072);
        alloc_map.insert("amqp::decode_delivery".to_string(), 98_304);
        alloc_map.insert("bson::decode_document".to_string(), 163_840);
        alloc_map.insert("gpui::layout_flexbox".to_string(), 65_536);

        let timeline = vec![
            TimelinePoint {
                bucket_label: "T-25s".to_string(),
                cpu_us: 1_820,
                alloc_bytes: 212_992,
                hotspot_fn: "kafka::decode_record_batch".to_string(),
            },
            TimelinePoint {
                bucket_label: "T-20s".to_string(),
                cpu_us: 2_140,
                alloc_bytes: 262_144,
                hotspot_fn: "zstd::decompress_frame".to_string(),
            },
            TimelinePoint {
                bucket_label: "T-15s".to_string(),
                cpu_us: 1_690,
                alloc_bytes: 180_224,
                hotspot_fn: "resp3::parse_bulk_string".to_string(),
            },
            TimelinePoint {
                bucket_label: "T-10s".to_string(),
                cpu_us: 2_610,
                alloc_bytes: 393_216,
                hotspot_fn: "kafka::decode_record_batch".to_string(),
            },
            TimelinePoint {
                bucket_label: "T-05s".to_string(),
                cpu_us: 1_310,
                alloc_bytes: 196_608,
                hotspot_fn: "amqp::decode_delivery".to_string(),
            },
            TimelinePoint {
                bucket_label: "Now".to_string(),
                cpu_us: 930,
                alloc_bytes: 131_072,
                hotspot_fn: "gpui::layout_flexbox".to_string(),
            },
        ];

        Self::from_folded(
            folded,
            &alloc_map,
            timeline,
            "chronotrace://local/vigil-broker-sample.folded",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_folded_stacks_and_ignores_comments_and_malformed_lines() {
        let input = "\
# ChronoTrace folded sample
main;worker;parse_json 300

malformed_without_weight
bad_weight abc
zero_weight;fn 0
main;worker;flush_disk 100
";
        let samples = parse_folded_stacks(input);
        assert_eq!(samples.len(), 2);
        assert_eq!(samples[0].frames, vec!["main", "worker", "parse_json"]);
        assert_eq!(samples[0].weight_us, 300);
        assert_eq!(samples[1].frames, vec!["main", "worker", "flush_disk"]);
        assert_eq!(samples[1].weight_us, 100);
    }

    #[test]
    fn aggregates_self_total_hotness_and_deduplicates_recursion() {
        let input = "\
root;recurse;recurse;leaf 600
root;other 400
";
        let samples = parse_folded_stacks(input);
        let mut allocs = BTreeMap::new();
        allocs.insert("leaf".to_string(), 4096);
        let frames = aggregate_flame_frames(&samples, &allocs);

        let root = frames.iter().find(|f| f.name == "root");
        assert!(root.is_some());
        if let Some(root) = root {
            assert_eq!(root.total_us, 1000);
            assert_eq!(root.self_us, 0);
            assert!((root.total_pct - 100.0).abs() < 0.01);
            assert_eq!(root.hotness, HotnessTier::Critical);
        }

        let recurse = frames.iter().find(|f| f.name == "recurse");
        assert!(recurse.is_some());
        if let Some(recurse) = recurse {
            // Recursive frame must not be double-counted within a single stack sample.
            assert_eq!(recurse.total_us, 600);
            assert_eq!(recurse.self_us, 0);
            assert_eq!(recurse.depth, 1);
            assert!((recurse.total_pct - 60.0).abs() < 0.01);
        }

        let leaf = frames.iter().find(|f| f.name == "leaf");
        assert!(leaf.is_some());
        if let Some(leaf) = leaf {
            assert_eq!(leaf.self_us, 600);
            assert_eq!(leaf.total_us, 600);
            assert_eq!(leaf.alloc_bytes, 4096);
            assert!((leaf.self_pct - 60.0).abs() < 0.01);
        }
    }

    #[test]
    fn default_sample_populates_frames_hotspots_and_timeline() {
        let snap = ChronoTraceSnapshot::default_sample();
        assert_eq!(snap.total_samples_us, 10_500);
        assert!(snap.total_alloc_bytes > 0);
        assert!(!snap.frames.is_empty());
        assert!(!snap.hotspots.is_empty());
        assert_eq!(snap.hotspots[0].name, "kafka::decode_record_batch");
        assert_eq!(snap.timeline.len(), 6);
    }
}
