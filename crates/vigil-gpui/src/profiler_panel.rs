#![forbid(unsafe_code)]
//! GPUI ChronoTrace Profiler Panel rendering FlameGraph bars, function-level
//! CPU/memory hotspots, and the timeline telemetry strip.

use gpui::{IntoElement, ParentElement, Styled, div, px, rgb};

use crate::chronotrace::{ChronoTraceSnapshot, HotnessTier};

const BG_BASE: u32 = 0x0F111A;
const BG_SURFACE: u32 = 0x171B29;
const BG_CARD: u32 = 0x1F2538;
const ACCENT: u32 = 0x7C3AED;
const TEXT_PRIMARY: u32 = 0xF3F4F6;
const TEXT_MUTED: u32 = 0x9CA3AF;
const GREEN: u32 = 0x22C55E;
const AMBER: u32 = 0xF59E0B;
const RED: u32 = 0xEF4444;

fn tier_color(tier: HotnessTier) -> u32 {
    match tier {
        HotnessTier::Critical => RED,
        HotnessTier::Hot => AMBER,
        HotnessTier::Warm => ACCENT,
        HotnessTier::Cool => GREEN,
    }
}

fn format_kib(bytes: u64) -> String {
    format!("{:.1} KiB", bytes as f64 / 1024.0)
}

/// Renders the ChronoTrace Profiler Panel (FlameGraph frames + Hotspot table + Timeline strip).
pub fn render_chronotrace_panel(snapshot: &ChronoTraceSnapshot) -> impl IntoElement {
    let mut flame_rows = div().flex().flex_col().gap_1();
    for frame in snapshot.frames.iter().take(8) {
        let color = tier_color(frame.hotness);
        let bar_width = (frame.total_pct * 4.2).clamp(24.0, 420.0) as f32;
        flame_rows = flame_rows.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .p_2()
                .rounded_sm()
                .bg(rgb(BG_BASE))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .w(px(bar_width))
                                .px_2()
                                .py_1()
                                .rounded_sm()
                                .bg(rgb(color))
                                .text_xs()
                                .text_color(rgb(0x0B0A10))
                                .child(format!("d{} {}", frame.depth, frame.name)),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(TEXT_MUTED))
                        .child(format!(
                            "total {:.1}% ({} us) | self {:.1}% ({} us)",
                            frame.total_pct, frame.total_us, frame.self_pct, frame.self_us
                        )),
                ),
        );
    }

    let mut hotspot_rows = div().flex().flex_col().gap_1();
    for hs in snapshot.hotspots.iter().filter(|f| f.self_us > 0).take(6) {
        let color = tier_color(hs.hotness);
        hotspot_rows = hotspot_rows.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .p_2()
                .rounded_sm()
                .bg(rgb(BG_CARD))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_PRIMARY))
                                .child(hs.name.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_MUTED))
                                .child(format!(
                                    "self: {} us ({:.1}%) | total: {} us | alloc: {}",
                                    hs.self_us,
                                    hs.self_pct,
                                    hs.total_us,
                                    format_kib(hs.alloc_bytes)
                                )),
                        ),
                )
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .bg(rgb(color))
                        .text_xs()
                        .text_color(rgb(0x0B0A10))
                        .child(hs.hotness.label()),
                ),
        );
    }

    let max_bucket_cpu = snapshot
        .timeline
        .iter()
        .map(|p| p.cpu_us)
        .max()
        .unwrap_or(1)
        .max(1);
    let mut timeline_strip = div().flex().flex_row().gap_2();
    for pt in &snapshot.timeline {
        let ratio = pt.cpu_us as f64 / max_bucket_cpu as f64;
        let color = if ratio >= 0.8 {
            RED
        } else if ratio >= 0.55 {
            AMBER
        } else {
            GREEN
        };
        timeline_strip = timeline_strip.child(
            div()
                .flex_1()
                .p_2()
                .rounded_sm()
                .bg(rgb(BG_CARD))
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_PRIMARY))
                                .child(pt.bucket_label.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(color))
                                .child(format!("{} us", pt.cpu_us)),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(TEXT_MUTED))
                        .child(format_kib(pt.alloc_bytes)),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(0xD8B4FE))
                        .child(pt.hotspot_fn.clone()),
                ),
        );
    }

    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_3()
        .rounded_md()
        .bg(rgb(BG_SURFACE))
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(TEXT_PRIMARY))
                        .child("ChronoTrace Profiler - FlameGraph, Hotspots & Timeline Telemetry"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(TEXT_MUTED))
                        .child(format!(
                            "total CPU: {} us | total alloc: {} | frames: {} | {}",
                            snapshot.total_samples_us,
                            format_kib(snapshot.total_alloc_bytes),
                            snapshot.frames.len(),
                            snapshot.source_label
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(TEXT_MUTED))
                        .child("FlameGraph Frames (collapsed-stack .folded aggregation)"),
                )
                .child(flame_rows),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(TEXT_MUTED))
                        .child("Function-Level CPU & Memory Hotspot Table"),
                )
                .child(hotspot_rows),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(TEXT_MUTED))
                        .child("Timeline Telemetry Strip"),
                )
                .child(timeline_strip),
        )
}
