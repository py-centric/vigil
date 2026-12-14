#![forbid(unsafe_code)]
//! GPUI ChronoTrace Profiler Panel rendering FlameGraph bars, function-level
//! CPU/memory hotspots, and the timeline telemetry strip with Fortune-500 tokens.

use gpui::{IntoElement, ParentElement, Styled, div, px, rgb};

use crate::brokers::format_tabular_u64;
use crate::chronotrace::{ChronoTraceSnapshot, HotnessTier};
use crate::theme::ThemePalette;

fn tier_color(tier: HotnessTier, palette: &ThemePalette) -> u32 {
    match tier {
        HotnessTier::Critical => palette.status_crit,
        HotnessTier::Hot => palette.status_warn,
        HotnessTier::Warm => palette.accent_primary,
        HotnessTier::Cool => palette.status_ok,
    }
}

fn format_kib(bytes: u64) -> String {
    format!("{:.1} KiB", bytes as f64 / 1024.0)
}

/// Renders the ChronoTrace Profiler Panel (FlameGraph frames + Hotspot table + Timeline strip).
pub fn render_chronotrace_panel(
    snapshot: &ChronoTraceSnapshot,
    palette: &ThemePalette,
) -> impl IntoElement {
    let mut flame_rows = div().flex().flex_col().gap_1();
    for frame in snapshot.frames.iter().take(6) {
        let color = tier_color(frame.hotness, palette);
        let bar_width = (frame.total_pct * 4.0).clamp(32.0, 400.0) as f32;
        flame_rows = flame_rows.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .px_2()
                .py_1()
                .rounded_sm()
                .bg(rgb(palette.bg_base))
                .border_1()
                .border_color(rgb(palette.border_hairline))
                .child(
                    div()
                        .w(px(bar_width))
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .bg(rgb(color))
                        .text_xs()
                        .text_color(rgb(palette.text_on_status))
                        .child(format!("d{} {}", frame.depth, frame.name)),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(palette.text_muted))
                        .child(format!(
                            "total {:5.1}% ({} us) | self {:5.1}% ({} us)",
                            frame.total_pct,
                            format_tabular_u64(frame.total_us),
                            frame.self_pct,
                            format_tabular_u64(frame.self_us)
                        )),
                ),
        );
    }

    let mut hotspot_rows = div().flex().flex_col().gap_1();
    for hs in snapshot.hotspots.iter().filter(|f| f.self_us > 0).take(5) {
        let color = tier_color(hs.hotness, palette);
        hotspot_rows =
            hotspot_rows.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .py_2()
                    .rounded_sm()
                    .bg(rgb(palette.bg_card))
                    .border_1()
                    .border_color(rgb(palette.border_hairline))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(palette.text_primary))
                                    .child(hs.name.clone()),
                            )
                            .child(div().text_xs().text_color(rgb(palette.text_muted)).child(
                                format!(
                                    "self: {} us ({:.1}%) | total: {} us | alloc: {}",
                                    format_tabular_u64(hs.self_us),
                                    hs.self_pct,
                                    format_tabular_u64(hs.total_us),
                                    format_kib(hs.alloc_bytes)
                                ),
                            )),
                    )
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .bg(rgb(color))
                            .text_xs()
                            .text_color(rgb(palette.text_on_status))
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
            palette.status_crit
        } else if ratio >= 0.55 {
            palette.status_warn
        } else {
            palette.status_ok
        };
        timeline_strip = timeline_strip.child(
            div()
                .flex_1()
                .p_2()
                .rounded_sm()
                .bg(rgb(palette.bg_card))
                .border_1()
                .border_color(rgb(palette.border_hairline))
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
                                .text_color(rgb(palette.text_primary))
                                .child(pt.bucket_label.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(color))
                                .child(format!("{} us", format_tabular_u64(pt.cpu_us))),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(palette.text_muted))
                        .child(format_kib(pt.alloc_bytes)),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(palette.code_text))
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
        .bg(rgb(palette.bg_surface))
        .border_1()
        .border_color(rgb(palette.border_hairline))
        .child(
            div()
                .flex()
                .flex_row()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(palette.text_primary))
                        .child("ChronoTrace Profiler - FlameGraph, Hotspots & Timeline Telemetry"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(palette.text_muted))
                        .child(format!(
                            "total CPU: {} us | total alloc: {} | frames: {} | {}",
                            format_tabular_u64(snapshot.total_samples_us),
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
                        .text_color(rgb(palette.text_muted))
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
                        .text_color(rgb(palette.text_muted))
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
                        .text_color(rgb(palette.text_muted))
                        .child("Timeline Telemetry Strip"),
                )
                .child(timeline_strip),
        )
}
