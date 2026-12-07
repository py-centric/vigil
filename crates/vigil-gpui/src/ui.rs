#![forbid(unsafe_code)]
//! GPUI workspace UI for `vigil-gpui`.

use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, Render, StatefulInteractiveElement,
    Styled, Window, div, rgb,
};

use crate::brokers::{
    AlertSeverity, BrokerEndpoints, BrokerKind, VigilSnapshot, format_readonly_payload,
    probe_all_brokers,
};
use crate::chronotrace::ChronoTraceSnapshot;
use crate::profiler_panel::render_chronotrace_panel;

const BG_BASE: u32 = 0x0F111A;
const BG_SURFACE: u32 = 0x171B29;
const BG_CARD: u32 = 0x1F2538;
const ACCENT: u32 = 0x7C3AED;
const TEXT_PRIMARY: u32 = 0xF3F4F6;
const TEXT_MUTED: u32 = 0x9CA3AF;
const GREEN: u32 = 0x22C55E;
const AMBER: u32 = 0xF59E0B;
const RED: u32 = 0xEF4444;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VigilTab {
    Overview,
    Kafka,
    Redis,
    RabbitMq,
    MongoDb,
    LagAlerts,
    ChronoTrace,
}

pub struct VigilWorkspace {
    pub endpoints: BrokerEndpoints,
    pub snapshot: VigilSnapshot,
    pub chronotrace: ChronoTraceSnapshot,
    pub active_tab: VigilTab,
    pub selected_resource: usize,
    pub redact_secrets: bool,
    pub status_line: String,
}

impl VigilWorkspace {
    pub fn new(endpoints: BrokerEndpoints) -> Self {
        let snapshot = probe_all_brokers(&endpoints);
        let chronotrace = ChronoTraceSnapshot::load_from_env_or_default();
        let online_count = snapshot.health.iter().filter(|h| h.online).count();
        Self {
            endpoints,
            snapshot,
            chronotrace,
            active_tab: VigilTab::Overview,
            selected_resource: 0,
            redact_secrets: true,
            status_line: format!(
                "Read-Only Mode Active | {online_count}/4 brokers online | Click any topic/queue to inspect payload"
            ),
        }
    }

    fn refresh(&mut self) {
        self.snapshot = probe_all_brokers(&self.endpoints);
        self.chronotrace = ChronoTraceSnapshot::load_from_env_or_default();
        let online_count = self.snapshot.health.iter().filter(|h| h.online).count();
        self.status_line = format!(
            "Refreshed broker probes & ChronoTrace snapshot | {online_count}/4 online | Read-Only Payload Viewer active"
        );
    }

    fn render_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs = [
            (VigilTab::Overview, "Overview"),
            (VigilTab::Kafka, "Kafka"),
            (VigilTab::Redis, "Redis"),
            (VigilTab::RabbitMq, "RabbitMQ"),
            (VigilTab::MongoDb, "MongoDB"),
            (VigilTab::LagAlerts, "Lag Alerts"),
            (VigilTab::ChronoTrace, "ChronoTrace"),
        ];
        let mut bar = div().flex().flex_row().gap_2().px_4().py_2().bg(rgb(BG_SURFACE));
        for (tab, label) in tabs {
            let active = self.active_tab == tab;
            bar = bar.child(
                div()
                    .id(label)
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgb(if active { ACCENT } else { BG_CARD }))
                    .text_sm()
                    .text_color(rgb(TEXT_PRIMARY))
                    .on_click(cx.listener(move |this, _ev, _win, cx| {
                        this.active_tab = tab;
                        cx.notify();
                    }))
                    .child(label),
            );
        }
        bar
    }

    fn render_broker_health_grid(&self) -> impl IntoElement {
        let mut row = div().flex().flex_row().gap_3();
        for h in &self.snapshot.health {
            let color = if h.online { GREEN } else { AMBER };
            row = row.child(
                div()
                    .flex_1()
                    .p_3()
                    .rounded_md()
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
                                    .text_sm()
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(h.kind.label()),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .rounded_sm()
                                    .bg(rgb(color))
                                    .text_xs()
                                    .text_color(rgb(0x0B0A10))
                                    .child(if h.online { "UP" } else { "OFFLINE" }),
                            ),
                    )
                    .child(div().text_xs().text_color(rgb(TEXT_MUTED)).child(h.endpoint.clone()))
                    .child(div().text_xs().text_color(rgb(color)).child(h.detail.clone())),
            );
        }
        row
    }

    fn render_resource_list(
        &self,
        filter: Option<BrokerKind>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut list = div().flex().flex_col().gap_2();
        for (idx, res) in self.snapshot.resources.iter().enumerate() {
            if let Some(kind) = filter
                && res.broker != kind
            {
                continue;
            }
            let selected = self.selected_resource == idx;
            let lag_color = if res.consumer_lag >= 1000 {
                RED
            } else if res.consumer_lag >= 100 {
                AMBER
            } else {
                GREEN
            };
            list = list.child(
                div()
                    .id(("res-row", idx))
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .p_3()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgb(if selected { 0x2E244D } else { BG_CARD }))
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
                                    .text_sm()
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(format!("[{}] {}", res.broker.label(), res.name)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_MUTED))
                                    .child(format!("partitions/keys: {}", res.partitions_or_keys)),
                            ),
                    )
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .bg(rgb(BG_SURFACE))
                            .text_xs()
                            .text_color(rgb(lag_color))
                            .child(format!("lag: {}", res.consumer_lag)),
                    ),
            );
        }
        list
    }

    fn render_alerts_panel(&self) -> impl IntoElement {
        let mut list = div().flex().flex_col().gap_2();
        for alert in &self.snapshot.alerts {
            let color = match alert.severity {
                AlertSeverity::Critical => RED,
                AlertSeverity::Warn => AMBER,
                AlertSeverity::Ok => GREEN,
            };
            list = list.child(
                div()
                    .p_3()
                    .rounded_md()
                    .bg(rgb(BG_CARD))
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(TEXT_PRIMARY))
                            .child(alert.message.clone()),
                    )
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .bg(rgb(color))
                            .text_xs()
                            .text_color(rgb(0x0B0A10))
                            .child(alert.severity.label()),
                    ),
            );
        }
        list
    }

    fn render_payload_viewer(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
            .rounded_md()
            .bg(rgb(BG_SURFACE))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(div().text_sm().text_color(rgb(TEXT_PRIMARY)).child(title))
                    .child(
                        div()
                            .id("toggle-redact")
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .cursor_pointer()
                            .bg(rgb(BG_CARD))
                            .text_xs()
                            .text_color(rgb(if self.redact_secrets { GREEN } else { AMBER }))
                            .on_click(cx.listener(|this, _ev, _win, cx| {
                                this.redact_secrets = !this.redact_secrets;
                                cx.notify();
                            }))
                            .child(if self.redact_secrets {
                                "PII/Secret Redaction: ON"
                            } else {
                                "PII/Secret Redaction: OFF"
                            }),
                    ),
            )
            .child(
                div()
                    .p_3()
                    .rounded_sm()
                    .bg(rgb(BG_BASE))
                    .text_xs()
                    .text_color(rgb(0xD8B4FE))
                    .child(body),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(TEXT_MUTED))
                    .child(format!("Read-only snapshot ({byte_len} bytes) - zero mutations permitted")),
            )
    }
}

impl Render for VigilWorkspace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let crit_count = self
            .snapshot
            .alerts
            .iter()
            .filter(|a| a.severity == AlertSeverity::Critical)
            .count();
        let main_view = match self.active_tab {
            VigilTab::Overview => self.render_resource_list(None, cx).into_any_element(),
            VigilTab::Kafka => self
                .render_resource_list(Some(BrokerKind::Kafka), cx)
                .into_any_element(),
            VigilTab::Redis => self
                .render_resource_list(Some(BrokerKind::Redis), cx)
                .into_any_element(),
            VigilTab::RabbitMq => self
                .render_resource_list(Some(BrokerKind::RabbitMq), cx)
                .into_any_element(),
            VigilTab::MongoDb => self
                .render_resource_list(Some(BrokerKind::MongoDb), cx)
                .into_any_element(),
            VigilTab::LagAlerts => self.render_alerts_panel().into_any_element(),
            VigilTab::ChronoTrace => render_chronotrace_panel(&self.chronotrace).into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(BG_BASE))
            .text_color(rgb(TEXT_PRIMARY))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .px_4()
                    .py_3()
                    .bg(rgb(0x161326))
                    .child(
                        div()
                            .text_lg()
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("PyCentric Vigil - Distributed Broker Observability"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .px_2()
                                    .py_1()
                                    .rounded_sm()
                                    .bg(rgb(if crit_count > 0 { RED } else { GREEN }))
                                    .text_xs()
                                    .text_color(rgb(0x0B0A10))
                                    .child(format!("Critical Lag Alerts: {crit_count}")),
                            )
                            .child(
                                div()
                                    .id("refresh-brokers")
                                    .px_3()
                                    .py_1()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .bg(rgb(ACCENT))
                                    .text_xs()
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .on_click(cx.listener(|this, _ev, _win, cx| {
                                        this.refresh();
                                        cx.notify();
                                    }))
                                    .child("Probe Brokers"),
                            ),
                    ),
            )
            .child(self.render_tabs(cx))
            .child(
                div()
                    .flex_1()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(self.render_broker_health_grid())
                    .child(main_view)
                    .child(self.render_payload_viewer(cx)),
            )
            .child(
                div()
                    .px_4()
                    .py_2()
                    .bg(rgb(BG_SURFACE))
                    .text_xs()
                    .text_color(rgb(TEXT_MUTED))
                    .child(self.status_line.clone()),
            )
    }
}
