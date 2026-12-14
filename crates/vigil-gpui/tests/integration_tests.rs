//! Integration and unit tests for `vigil-gpui` crate.

use vigil_gpui::brokers::{
    AlertSeverity, AlertThresholds, BrokerEndpoints, BrokerKind, ResourceSort, SeverityFilter,
    default_cluster_profiles, evaluate_lag_alerts, filter_and_sort_resources,
    format_readonly_payload, format_tabular_u64, probe_all_brokers_with_config,
};
use vigil_gpui::chronotrace::{
    ChronoTraceSnapshot, HotnessTier, aggregate_flame_frames, parse_folded_stacks,
};
use vigil_gpui::theme::{ThemeMode, contrast_ratio, validate_palette_contrast};

#[test]
fn tabular_formatter_inserts_commas() {
    assert_eq!(format_tabular_u64(0), "0");
    assert_eq!(format_tabular_u64(999), "999");
    assert_eq!(format_tabular_u64(1_420), "1,420");
    assert_eq!(format_tabular_u64(12_450_000), "12,450,000");
}

#[test]
fn lag_alert_engine_classifies_ok_warn_critical() {
    let resources = vigil_gpui::brokers::default_inspected_resources();
    let alerts = evaluate_lag_alerts(&resources, 100, 1000);
    assert!(alerts.iter().any(|a| a.severity == AlertSeverity::Critical));
    assert!(alerts.iter().any(|a| a.severity == AlertSeverity::Warn));
    assert!(alerts.iter().any(|a| a.severity == AlertSeverity::Ok));
}

#[test]
fn readonly_payload_viewer_redacts_sensitive_fields() {
    let raw = r#"{"user":"alice","token":"tok_123","password":"pw","amount_cents":500}"#;
    let redacted = format_readonly_payload(raw, true);
    assert!(redacted.contains("[REDACTED]"));
    assert!(!redacted.contains("tok_123"));
    assert!(!redacted.contains("\"pw\""));
    assert!(redacted.contains("500"));
}

#[test]
fn readonly_payload_viewer_preserves_structure_when_not_redacting() {
    let raw = r#"{"user":"alice","token":"tok_123"}"#;
    let formatted = format_readonly_payload(raw, false);
    assert!(formatted.contains("tok_123"));
    assert!(formatted.contains("alice"));
}

#[test]
fn probe_handles_unreachable_local_ports_cleanly() {
    let eps = BrokerEndpoints {
        kafka: "127.0.0.1:1".to_string(),
        redis: "127.0.0.1:1".to_string(),
        rabbitmq: "127.0.0.1:1".to_string(),
        mongodb: "127.0.0.1:1".to_string(),
    };
    let snap = probe_all_brokers_with_config(&eps, &AlertThresholds::default());
    assert_eq!(snap.health.len(), 4);
    assert!(snap.health.iter().all(|h| !h.online));
    // All should have Unreachable detail
    for h in &snap.health {
        assert!(h.detail.contains("Unreachable"));
    }
}

#[test]
fn filter_and_sort_resources_applies_severity_and_order() {
    let resources = vigil_gpui::brokers::default_inspected_resources();
    let thresholds = AlertThresholds::default();
    let crit = filter_and_sort_resources(
        &resources,
        None,
        SeverityFilter::CriticalOnly,
        thresholds,
        ResourceSort::LagDesc,
    );
    assert_eq!(crit.len(), 1);
    assert_eq!(resources[crit[0]].name, "payments.settlement.v1");

    let mongo_crit = filter_and_sort_resources(
        &resources,
        Some(BrokerKind::MongoDb),
        SeverityFilter::CriticalOnly,
        thresholds,
        ResourceSort::LagDesc,
    );
    assert!(mongo_crit.is_empty());
}

#[test]
fn default_cluster_profiles_preserve_primary_endpoints() {
    let custom = BrokerEndpoints {
        kafka: "10.0.0.10:9092".to_string(),
        ..BrokerEndpoints::default()
    };
    let profiles = default_cluster_profiles(&custom);
    assert_eq!(profiles.len(), 3);
    assert_eq!(profiles[0].endpoints.kafka, "10.0.0.10:9092");
}

#[test]
fn cluster_profile_sla_targets_are_ordered() {
    let eps = BrokerEndpoints::default();
    let profiles = default_cluster_profiles(&eps);
    // PROD should have highest SLA, DR next, STAGING lowest
    assert!(profiles[0].sla_target_pct >= profiles[1].sla_target_pct);
    assert!(profiles[0].sla_target_pct >= profiles[2].sla_target_pct);
}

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
    let mut allocs = std::collections::BTreeMap::new();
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

#[test]
fn hotness_tier_classification_boundaries() {
    assert_eq!(HotnessTier::from_pct(50.0), HotnessTier::Critical);
    assert_eq!(HotnessTier::from_pct(40.0), HotnessTier::Critical);
    assert_eq!(HotnessTier::from_pct(30.0), HotnessTier::Hot);
    assert_eq!(HotnessTier::from_pct(20.0), HotnessTier::Hot);
    assert_eq!(HotnessTier::from_pct(15.0), HotnessTier::Warm);
    assert_eq!(HotnessTier::from_pct(8.0), HotnessTier::Warm);
    assert_eq!(HotnessTier::from_pct(5.0), HotnessTier::Cool);
    assert_eq!(HotnessTier::from_pct(0.0), HotnessTier::Cool);
}

#[test]
fn theme_cycles_across_all_four_pycentric_modes() {
    let m0 = ThemeMode::Light;
    let m1 = m0.next();
    let m2 = m1.next();
    let m3 = m2.next();
    let m4 = m3.next();
    assert_eq!(m1, ThemeMode::Dark);
    assert_eq!(m2, ThemeMode::WarmPaper);
    assert_eq!(m3, ThemeMode::HighContrast);
    assert_eq!(m4, ThemeMode::Light);
}

#[test]
fn palettes_use_distinct_backgrounds() {
    let light = ThemeMode::Light.palette();
    let dark = ThemeMode::Dark.palette();
    let warm = ThemeMode::WarmPaper.palette();
    let hc = ThemeMode::HighContrast.palette();
    assert_eq!(light.bg_base, 0xF8F7FC);
    assert_eq!(dark.bg_base, 0x0B0F19);
    assert_eq!(warm.bg_base, 0xFDF8F3);
    assert_eq!(hc.bg_base, 0x000000);
    assert_ne!(light.bg_base, dark.bg_base);
    assert_ne!(light.bg_base, warm.bg_base);
    assert_ne!(dark.bg_base, hc.bg_base);
}

#[test]
fn all_palettes_pass_wcag_aa_for_primary_text() {
    for mode in [
        ThemeMode::Light,
        ThemeMode::Dark,
        ThemeMode::WarmPaper,
        ThemeMode::HighContrast,
    ] {
        let palette = mode.palette();
        let results = validate_palette_contrast(&palette);
        let primary = results
            .iter()
            .find(|(name, _, _, _)| name == "text_primary on bg_base");
        assert!(primary.is_some(), "primary contrast check must exist");
        if let Some(primary) = primary {
            assert!(
                primary.2,
                "Theme {:?} primary text contrast {:.2}:1 fails WCAG AA",
                mode, primary.1
            );
        }
    }
}

#[test]
fn high_contrast_palette_passes_wcag_aaa_for_primary_text() {
    let palette = ThemeMode::HighContrast.palette();
    let results = validate_palette_contrast(&palette);
    let primary = results
        .iter()
        .find(|(name, _, _, _)| name == "text_primary on bg_base");
    assert!(primary.is_some(), "primary contrast check must exist");
    if let Some(primary) = primary {
        assert!(
            primary.3,
            "HighContrast primary text contrast {:.2}:1 fails WCAG AAA",
            primary.1
        );
    }
}

#[test]
fn contrast_ratio_calculation_correct() {
    // Black on white = 21:1
    assert!((contrast_ratio(0x000000, 0xFFFFFF) - 21.0).abs() < 0.1);
    // White on black = 21:1
    assert!((contrast_ratio(0xFFFFFF, 0x000000) - 21.0).abs() < 0.1);
    // Same color = 1:1
    assert!((contrast_ratio(0x808080, 0x808080) - 1.0).abs() < 0.01);
}

#[test]
fn validate_palette_contrast_returns_all_checks() {
    let palette = ThemeMode::Dark.palette();
    let results = validate_palette_contrast(&palette);
    assert_eq!(results.len(), 8); // 8 contrast checks
    for (name, ratio, aa, aaa) in results {
        assert!(ratio >= 1.0, "{} ratio should be >= 1.0", name);
        assert!(ratio <= 21.0, "{} ratio should be <= 21.0", name);
        // AAA implies AA
        if aaa {
            assert!(aa, "{} AAA pass should imply AA pass", name);
        }
    }
}

#[test]
fn broker_kind_labels_and_protocols() {
    assert_eq!(BrokerKind::Kafka.label(), "Kafka");
    assert_eq!(BrokerKind::Redis.label(), "Redis");
    assert_eq!(BrokerKind::RabbitMq.label(), "RabbitMQ");
    assert_eq!(BrokerKind::MongoDb.label(), "MongoDB");

    assert_eq!(BrokerKind::Kafka.protocol(), "TCP/Binary");
    assert_eq!(BrokerKind::Redis.protocol(), "RESP3 PING");
    assert_eq!(BrokerKind::RabbitMq.protocol(), "AMQP/Mgmt");
    assert_eq!(BrokerKind::MongoDb.protocol(), "Wire/TCP");
}

#[test]
fn alert_severity_labels() {
    assert_eq!(AlertSeverity::Ok.label(), "OK");
    assert_eq!(AlertSeverity::Warn.label(), "WARN");
    assert_eq!(AlertSeverity::Critical.label(), "CRITICAL");
}

#[test]
fn severity_filter_labels() {
    assert_eq!(SeverityFilter::All.label(), "All");
    assert_eq!(SeverityFilter::WarnAndCritical.label(), "Warn+");
    assert_eq!(SeverityFilter::CriticalOnly.label(), "Critical");
}

#[test]
fn resource_sort_labels() {
    assert_eq!(ResourceSort::LagDesc.label(), "Lag Desc");
    assert_eq!(ResourceSort::NameAsc.label(), "Name A-Z");
    assert_eq!(ResourceSort::PartitionsDesc.label(), "Partitions");
}
