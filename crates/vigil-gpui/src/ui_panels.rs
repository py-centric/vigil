#![forbid(unsafe_code)]
//! Secondary workspace panels for `vigil-gpui`:
//! - Filterable/sortable Live Queue/Topic & Metric Inspector (with empty state)
//! - Lag Alerts & SLA panel
//! - Alerting / Threshold Settings panel
//! - Read-Only Payload Viewer with POPIA/GDPR Secret Redaction
//! - Keyboard Shortcuts Help panel

use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled,
    div, rgb,
};

use crate::brokers::{
    AlertSeverity, AlertThresholds, BrokerKind, ResourceSort, SeverityFilter,
    filter_and_sort_resources, format_readonly_payload, format_tabular_u64,
};
use crate::theme::ThemePalette;
use crate::ui::VigilWorkspace;

impl VigilWorkspace {
    pub(crate) fn render_resource_inspector(
        &self,
        filter: Option<BrokerKind>,
        p: &ThemePalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let severities = [
            SeverityFilter::All,
            SeverityFilter::WarnAndCritical,
            SeverityFilter::CriticalOnly,
        ];
        let mut sev_bar = div().flex().flex_row().gap_1().items_center();
        for (idx, sev) in severities.into_iter().enumerate() {
            let active = self.severity_filter == sev;
            sev_bar = sev_bar.child(
                div()
                    .id(("sev-filter", idx))
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .border_1()
                    .border_color(rgb(if active {
                        p.accent_primary
                    } else {
                        p.border_hairline
                    }))
                    .bg(rgb(if active { p.accent_soft_bg } else { p.bg_card }))
                    .text_xs()
                    .text_color(rgb(if active { p.text_primary } else { p.text_muted }))
                    .on_click(cx.listener(move |this, _ev, _win, cx| {
                        this.severity_filter = sev;
                        cx.notify();
                    }))
                    .child(sev.label()),
            );
        }

        let sorts = [
            ResourceSort::LagDesc,
            ResourceSort::NameAsc,
            ResourceSort::PartitionsDesc,
        ];
        let mut sort_bar = div().flex().flex_row().gap_1().items_center();
        for (idx, srt) in sorts.into_iter().enumerate() {
            let active = self.sort_order == srt;
            sort_bar = sort_bar.child(
                div()
                    .id(("sort-order", idx))
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .border_1()
                    .border_color(rgb(if active {
                        p.accent_primary
                    } else {
                        p.border_hairline
                    }))
                    .bg(rgb(if active { p.accent_soft_bg } else { p.bg_card }))
                    .text_xs()
                    .text_color(rgb(if active { p.text_primary } else { p.text_muted }))
                    .on_click(cx.listener(move |this, _ev, _win, cx| {
                        this.sort_order = srt;
                        cx.notify();
                    }))
                    .child(srt.label()),
            );
        }

        let visible_indices = filter_and_sort_resources(
            &self.snapshot.resources,
            filter,
            self.severity_filter,
            self.thresholds,
            self.sort_order,
        );

        let mut list = div().flex().flex_col().gap_2();
        if visible_indices.is_empty() {
            list = list.child(
                div()
                    .p_4()
                    .rounded_sm()
                    .bg(rgb(p.bg_card))
                    .border_1()
                    .border_color(rgb(p.border_hairline))
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(p.text_primary))
                                    .child("No streams or queues match the active filter."),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(p.text_muted))
                                    .child("Reset severity filters or switch broker tabs to inspect all resources."),
                            ),
                    )
                    .child(
                        div()
                            .id("reset-filters-btn")
                            .px_3()
                            .py_1()
                            .rounded_sm()
                            .cursor_pointer()
                            .bg(rgb(p.accent_primary))
                            .text_xs()
                            .text_color(rgb(p.text_on_accent))
                            .on_click(cx.listener(|this, _ev, _win, cx| {
                                this.reset_filters();
                                cx.notify();
                            }))
                            .child("Reset Filters"),
                    ),
            );
        } else {
            for idx in visible_indices {
                let res = &self.snapshot.resources[idx];
                let selected = self.selected_resource == idx;
                let lag_color = if res.consumer_lag >= self.thresholds.critical_lag {
                    p.status_crit
                } else if res.consumer_lag >= self.thresholds.warn_lag {
                    p.status_warn
                } else {
                    p.status_ok
                };
                list = list.child(
                    div()
                        .id(("res-row", idx))
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .px_3()
                        .py_2()
                        .rounded_sm()
                        .cursor_pointer()
                        .border_1()
                        .border_color(rgb(if selected {
                            p.accent_primary
                        } else {
                            p.border_hairline
                        }))
                        .bg(rgb(if selected {
                            p.accent_soft_bg
                        } else {
                            p.bg_card
                        }))
                        .on_click(cx.listener(move |this, _ev, _win, cx| {
                            this.selected_resource = idx;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .gap_2()
                                        .items_center()
                                        .child(
                                            div()
                                                .px_1()
                                                .rounded_sm()
                                                .bg(rgb(p.bg_elevated))
                                                .text_xs()
                                                .text_color(rgb(p.accent_primary))
                                                .child(res.broker.label()),
                                        )
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(rgb(p.text_primary))
                                                .child(res.name.clone()),
                                        ),
                                )
                                .child(div().text_xs().text_color(rgb(p.text_muted)).child(
                                    format!(
                                        "group: {} | partitions/keys: {} | throughput: {} msg/s",
                                        res.consumer_group,
                                        res.partitions_or_keys,
                                        format_tabular_u64(u64::from(res.throughput_msg_s))
                                    ),
                                )),
                        )
                        .child(
                            div()
                                .px_2()
                                .py_1()
                                .rounded_sm()
                                .bg(rgb(p.bg_surface))
                                .border_1()
                                .border_color(rgb(lag_color))
                                .text_xs()
                                .text_color(rgb(lag_color))
                                .child(format!("lag: {}", format_tabular_u64(res.consumer_lag))),
                        ),
                );
            }
        }

        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded_sm()
            .bg(rgb(p.bg_surface))
            .border_1()
            .border_color(rgb(p.border_hairline))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(p.text_primary))
                            .child("Live Queue, Topic & Stream Inspector"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_3()
                            .items_center()
                            .child(sev_bar)
                            .child(sort_bar),
                    ),
            )
            .child(list)
    }

    pub(crate) fn render_alerts_panel(&self, p: &ThemePalette) -> impl IntoElement {
        let mut list = div().flex().flex_col().gap_2();
        for alert in &self.snapshot.alerts {
            let color = match alert.severity {
                AlertSeverity::Critical => p.status_crit,
                AlertSeverity::Warn => p.status_warn,
                AlertSeverity::Ok => p.status_ok,
            };
            list = list.child(
                div()
                    .px_3()
                    .py_2()
                    .rounded_sm()
                    .bg(rgb(p.bg_card))
                    .border_1()
                    .border_color(rgb(p.border_hairline))
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(p.text_primary))
                                    .child(alert.message.clone()),
                            )
                            .child(div().text_xs().text_color(rgb(p.text_muted)).child(format!(
                                "broker: {} | resource: {} | lag: {} | threshold: {}",
                                alert.broker.label(),
                                alert.resource,
                                format_tabular_u64(alert.lag),
                                format_tabular_u64(alert.threshold)
                            ))),
                    )
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .bg(rgb(color))
                            .text_xs()
                            .text_color(rgb(p.text_on_status))
                            .child(alert.severity.label()),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded_sm()
            .bg(rgb(p.bg_surface))
            .border_1()
            .border_color(rgb(p.border_hairline))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(p.text_primary))
                    .child("Lag Alerts & SLA Threshold Evaluations"),
            )
            .child(list)
    }

    pub(crate) fn render_settings_panel(
        &self,
        p: &ThemePalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let warn_presets: [u64; 4] = [50, 100, 250, 500];
        let crit_presets: [u64; 4] = [500, 1000, 2000, 5000];
        let timeout_presets: [u64; 3] = [150, 250, 500];

        let mut warn_row = div().flex().flex_row().gap_2();
        for val in warn_presets {
            let active = self.thresholds.warn_lag == val;
            let current = self.thresholds;
            warn_row = warn_row.child(
                div()
                    .id(("warn-preset", val as usize))
                    .px_3()
                    .py_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .border_1()
                    .border_color(rgb(if active {
                        p.status_warn
                    } else {
                        p.border_hairline
                    }))
                    .bg(rgb(if active { p.accent_soft_bg } else { p.bg_card }))
                    .text_xs()
                    .text_color(rgb(p.text_primary))
                    .on_click(cx.listener(move |this, _ev, _win, cx| {
                        let next = AlertThresholds {
                            warn_lag: val,
                            critical_lag: current.critical_lag.max(val + 100),
                            probe_timeout_ms: current.probe_timeout_ms,
                        };
                        this.apply_thresholds(next);
                        cx.notify();
                    }))
                    .child(format!("{} msgs", format_tabular_u64(val))),
            );
        }

        let mut crit_row = div().flex().flex_row().gap_2();
        for val in crit_presets {
            let active = self.thresholds.critical_lag == val;
            let current = self.thresholds;
            crit_row = crit_row.child(
                div()
                    .id(("crit-preset", val as usize))
                    .px_3()
                    .py_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .border_1()
                    .border_color(rgb(if active {
                        p.status_crit
                    } else {
                        p.border_hairline
                    }))
                    .bg(rgb(if active { p.accent_soft_bg } else { p.bg_card }))
                    .text_xs()
                    .text_color(rgb(p.text_primary))
                    .on_click(cx.listener(move |this, _ev, _win, cx| {
                        let next = AlertThresholds {
                            warn_lag: current.warn_lag.min(val.saturating_sub(50)),
                            critical_lag: val,
                            probe_timeout_ms: current.probe_timeout_ms,
                        };
                        this.apply_thresholds(next);
                        cx.notify();
                    }))
                    .child(format!("{} msgs", format_tabular_u64(val))),
            );
        }

        let mut timeout_row = div().flex().flex_row().gap_2();
        for val in timeout_presets {
            let active = self.thresholds.probe_timeout_ms == val;
            let current = self.thresholds;
            timeout_row = timeout_row.child(
                div()
                    .id(("timeout-preset", val as usize))
                    .px_3()
                    .py_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .border_1()
                    .border_color(rgb(if active {
                        p.accent_primary
                    } else {
                        p.border_hairline
                    }))
                    .bg(rgb(if active { p.accent_soft_bg } else { p.bg_card }))
                    .text_xs()
                    .text_color(rgb(p.text_primary))
                    .on_click(cx.listener(move |this, _ev, _win, cx| {
                        let next = AlertThresholds {
                            probe_timeout_ms: val,
                            ..current
                        };
                        this.apply_thresholds(next);
                        cx.notify();
                    }))
                    .child(format!("{val} ms")),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .rounded_sm()
            .bg(rgb(p.bg_surface))
            .border_1()
            .border_color(rgb(p.border_hairline))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(p.text_primary))
                    .child("Alerting Thresholds & TCP Probe Configuration"),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child("Warning Lag Threshold (triggers WARN severity)"),
                    )
                    .child(warn_row),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child("Critical Lag Threshold (triggers CRITICAL severity)"),
                    )
                    .child(crit_row),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child("Bounded TCP Probe Timeout"),
                    )
                    .child(timeout_row),
            )
    }

    pub(crate) fn render_payload_viewer(
        &self,
        p: &ThemePalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let selected = self
            .snapshot
            .resources
            .get(self.selected_resource)
            .or_else(|| self.snapshot.resources.first());
        let (title, body, byte_len) = match selected {
            Some(res) => {
                let formatted = format_readonly_payload(&res.sample_payload, self.redact_secrets);
                let bytes = formatted.len();
                (
                    format!("Read-Only Payload: [{}] {}", res.broker.label(), res.name),
                    formatted,
                    bytes,
                )
            }
            None => (
                "Read-Only Payload Viewer".to_string(),
                "No resource selected.".to_string(),
                0,
            ),
        };

        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded_sm()
            .bg(rgb(p.bg_surface))
            .border_1()
            .border_color(rgb(p.border_hairline))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(div().text_sm().text_color(rgb(p.text_primary)).child(title))
                    .child(
                        div()
                            .id("toggle-redact")
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .cursor_pointer()
                            .bg(rgb(p.bg_card))
                            .border_1()
                            .border_color(rgb(if self.redact_secrets {
                                p.status_ok
                            } else {
                                p.status_warn
                            }))
                            .text_xs()
                            .text_color(rgb(if self.redact_secrets {
                                p.status_ok
                            } else {
                                p.status_warn
                            }))
                            .on_click(cx.listener(|this, _ev, _win, cx| {
                                this.redact_secrets = !this.redact_secrets;
                                cx.notify();
                            }))
                            .child(if self.redact_secrets {
                                "POPIA/GDPR Redaction: ON"
                            } else {
                                "POPIA/GDPR Redaction: OFF"
                            }),
                    ),
            )
            .child(
                div()
                    .p_3()
                    .rounded_sm()
                    .bg(rgb(p.code_bg))
                    .border_1()
                    .border_color(rgb(p.border_hairline))
                    .text_xs()
                    .text_color(rgb(p.code_text))
                    .child(body),
            )
            .child(div().text_xs().text_color(rgb(p.text_muted)).child(format!(
                "Read-only snapshot ({byte_len} bytes) | Zero broker mutations permitted"
            )))
    }

    pub(crate) fn render_shortcuts_overlay(
        &self,
        p: &ThemePalette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let bindings = [
            (
                "Click Cluster Pill",
                "Switch active broker cluster profile (PROD / STAGING / DR)",
            ),
            (
                "Click Theme Pill",
                "Switch Obsidian Dark / Daylight Ivory / High-Contrast AAA",
            ),
            (
                "Click Probe Brokers",
                "Run bounded TCP/RESP3 health probes across all 4 brokers",
            ),
            (
                "Click Severity / Sort",
                "Filter resources by Warn+/Critical or sort by Lag/Name",
            ),
            (
                "Click Redaction Toggle",
                "Enable/disable POPIA & GDPR secret field redaction",
            ),
            (
                "Settings Tab",
                "Adjust Warn/Critical lag thresholds and TCP probe timeouts",
            ),
        ];

        let mut rows = div().flex().flex_col().gap_1();
        for (key, desc) in bindings {
            rows = rows.child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .bg(rgb(p.bg_card))
                    .border_1()
                    .border_color(rgb(p.border_hairline))
                    .child(div().text_xs().text_color(rgb(p.accent_primary)).child(key))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(p.text_secondary))
                            .child(desc),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded_sm()
            .bg(rgb(p.bg_surface))
            .border_1()
            .border_color(rgb(p.accent_primary))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(p.text_primary))
                            .child("Operator Shortcuts & Quick Reference"),
                    )
                    .child(
                        div()
                            .id("close-shortcuts")
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .cursor_pointer()
                            .bg(rgb(p.bg_card))
                            .border_1()
                            .border_color(rgb(p.border_hairline))
                            .text_xs()
                            .text_color(rgb(p.text_primary))
                            .on_click(cx.listener(|this, _ev, _win, cx| {
                                this.show_shortcuts = false;
                                cx.notify();
                            }))
                            .child("Close"),
                    ),
            )
            .child(rows)
    }
}
