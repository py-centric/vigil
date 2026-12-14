#![forbid(unsafe_code)]
//! Fortune-500 GPUI workspace UI for `vigil-gpui`.

use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, Render, StatefulInteractiveElement,
    Styled, Window, div, rgb,
};

use crate::brokers::{
    AlertSeverity, AlertThresholds, BrokerEndpoints, BrokerKind, ClusterProfile, ResourceSort,
    SeverityFilter, VigilSnapshot, default_cluster_profiles, evaluate_lag_alerts,
    format_tabular_u64, probe_all_brokers_with_config,
};
use crate::chronotrace::ChronoTraceSnapshot;
use crate::profiler_panel::render_chronotrace_panel;
use crate::theme::{ThemeMode, ThemePalette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VigilTab {
    Overview,
    Kafka,
    Redis,
    RabbitMq,
    MongoDb,
    LagAlerts,
    ChronoTrace,
    Settings,
}

pub struct VigilWorkspace {
    pub profiles: Vec<ClusterProfile>,
    pub active_profile: usize,
    pub thresholds: AlertThresholds,
    pub snapshot: VigilSnapshot,
    pub chronotrace: ChronoTraceSnapshot,
    pub theme: ThemeMode,
    pub active_tab: VigilTab,
    pub severity_filter: SeverityFilter,
    pub sort_order: ResourceSort,
    pub selected_resource: usize,
    pub redact_secrets: bool,
    pub show_onboarding: bool,
    pub show_shortcuts: bool,
    pub is_probing: bool,
    pub probe_count: u64,
    pub status_line: String,
}

impl VigilWorkspace {
    pub fn new(endpoints: BrokerEndpoints) -> Self {
        let profiles = default_cluster_profiles(&endpoints);
        let thresholds = AlertThresholds::default();
        let snapshot = probe_all_brokers_with_config(&endpoints, &thresholds);
        let chronotrace = ChronoTraceSnapshot::load_from_env_or_default();
        let online_count = snapshot.health.iter().filter(|h| h.online).count();
        Self {
            profiles,
            active_profile: 0,
            thresholds,
            snapshot,
            chronotrace,
            theme: ThemeMode::Dark,
            active_tab: VigilTab::Overview,
            severity_filter: SeverityFilter::All,
            sort_order: ResourceSort::LagDesc,
            selected_resource: 0,
            redact_secrets: true,
            show_onboarding: true,
            show_shortcuts: false,
            is_probing: false,
            probe_count: 1,
            status_line: format!(
                "Profile: prod-za-jhb-01 | {online_count}/4 brokers online | Read-Only TCP Probe Mode | Press ? for shortcuts"
            ),
        }
    }

    pub fn active_cluster(&self) -> Option<&ClusterProfile> {
        self.profiles
            .get(self.active_profile)
            .or_else(|| self.profiles.first())
    }

    pub fn switch_profile(&mut self, idx: usize) {
        if idx < self.profiles.len() {
            self.active_profile = idx;
            self.refresh();
        }
    }

    pub fn refresh(&mut self) {
        self.is_probing = true;
        if let Some(cluster) = self.active_cluster().cloned() {
            self.snapshot = probe_all_brokers_with_config(&cluster.endpoints, &self.thresholds);
            self.chronotrace = ChronoTraceSnapshot::load_from_env_or_default();
            self.probe_count = self.probe_count.saturating_add(1);
            let online_count = self.snapshot.health.iter().filter(|h| h.online).count();
            self.status_line = format!(
                "Profile: {} ({}) | Probe #{} complete | {online_count}/4 brokers online | Timeout: {} ms",
                cluster.name, cluster.region, self.probe_count, self.thresholds.probe_timeout_ms
            );
        }
        self.is_probing = false;
    }

    pub fn apply_thresholds(&mut self, thresholds: AlertThresholds) {
        self.thresholds = thresholds;
        self.snapshot.alerts = evaluate_lag_alerts(
            &self.snapshot.resources,
            self.thresholds.warn_lag,
            self.thresholds.critical_lag,
        );
        self.status_line = format!(
            "Alert thresholds updated | Warn >= {} | Critical >= {} | Probe timeout: {} ms",
            format_tabular_u64(self.thresholds.warn_lag),
            format_tabular_u64(self.thresholds.critical_lag),
            self.thresholds.probe_timeout_ms
        );
    }

    pub fn reset_filters(&mut self) {
        self.severity_filter = SeverityFilter::All;
        self.sort_order = ResourceSort::LagDesc;
        self.status_line = "Filters reset to All severities (Lag Desc)".to_string();
    }

    fn render_header(&self, p: &ThemePalette, cx: &mut Context<Self>) -> impl IntoElement {
        let mut cluster_pills = div().flex().flex_row().gap_1().items_center();
        for (idx, prof) in self.profiles.iter().enumerate() {
            let active = idx == self.active_profile;
            cluster_pills = cluster_pills.child(
                div()
                    .id(("cluster-prof", idx))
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
                        this.switch_profile(idx);
                        cx.notify();
                    }))
                    .child(format!("{} [{}]", prof.name, prof.environment)),
            );
        }

        let themes = [
            ThemeMode::Light,
            ThemeMode::Dark,
            ThemeMode::WarmPaper,
            ThemeMode::HighContrast,
        ];
        let mut theme_pills = div().flex().flex_row().gap_1().items_center();
        for (idx, mode) in themes.into_iter().enumerate() {
            let active = self.theme == mode;
            theme_pills = theme_pills.child(
                div()
                    .id(("theme-mode", idx))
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
                    .bg(rgb(if active { p.accent_primary } else { p.bg_card }))
                    .text_xs()
                    .text_color(rgb(if active {
                        p.text_on_accent
                    } else {
                        p.text_muted
                    }))
                    .on_click(cx.listener(move |this, _ev, _win, cx| {
                        this.theme = mode;
                        cx.notify();
                    }))
                    .child(mode.label()),
            );
        }

        div()
            .flex()
            .flex_row()
            .justify_between()
            .items_center()
            .px_4()
            .py_3()
            .bg(rgb(p.bg_header))
            .border_b_1()
            .border_color(rgb(p.border_hairline))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_3()
                    .items_center()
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
                                    .bg(rgb(p.accent_deep))
                                    .text_xs()
                                    .text_color(rgb(p.text_on_accent))
                                    .child("VIGIL"),
                            )
                            .child(
                                div()
                                    .text_base()
                                    .text_color(rgb(p.text_primary))
                                    .child("PyCentric Broker & Telemetry Inspector"),
                            ),
                    )
                    .child(cluster_pills),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .items_center()
                    .child(theme_pills)
                    .child(
                        div()
                            .id("toggle-shortcuts")
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .cursor_pointer()
                            .border_1()
                            .border_color(rgb(p.border_hairline))
                            .bg(rgb(if self.show_shortcuts {
                                p.accent_soft_bg
                            } else {
                                p.bg_card
                            }))
                            .text_xs()
                            .text_color(rgb(p.text_primary))
                            .on_click(cx.listener(|this, _ev, _win, cx| {
                                this.show_shortcuts = !this.show_shortcuts;
                                cx.notify();
                            }))
                            .child("Shortcuts (?)"),
                    )
                    .child(
                        div()
                            .id("refresh-brokers")
                            .px_3()
                            .py_1()
                            .rounded_sm()
                            .cursor_pointer()
                            .bg(rgb(p.accent_primary))
                            .text_xs()
                            .text_color(rgb(p.text_on_accent))
                            .on_click(cx.listener(|this, _ev, _win, cx| {
                                this.refresh();
                                cx.notify();
                            }))
                            .child(if self.is_probing {
                                "Probing..."
                            } else {
                                "Probe Brokers"
                            }),
                    ),
            )
    }

    fn render_tabs(&self, p: &ThemePalette, cx: &mut Context<Self>) -> impl IntoElement {
        let crit_count = self
            .snapshot
            .alerts
            .iter()
            .filter(|a| a.severity == AlertSeverity::Critical)
            .count();
        let tabs = [
            (VigilTab::Overview, "Overview".to_string()),
            (VigilTab::Kafka, "Kafka".to_string()),
            (VigilTab::Redis, "Redis".to_string()),
            (VigilTab::RabbitMq, "RabbitMQ".to_string()),
            (VigilTab::MongoDb, "MongoDB".to_string()),
            (VigilTab::LagAlerts, format!("Alerts & SLA ({crit_count})")),
            (VigilTab::ChronoTrace, "ChronoTrace".to_string()),
            (VigilTab::Settings, "Settings".to_string()),
        ];

        let mut bar = div()
            .flex()
            .flex_row()
            .gap_2()
            .px_4()
            .py_2()
            .bg(rgb(p.bg_surface))
            .border_b_1()
            .border_color(rgb(p.border_hairline));
        for (idx, (tab, label)) in tabs.into_iter().enumerate() {
            let active = self.active_tab == tab;
            bar = bar.child(
                div()
                    .id(("nav-tab", idx))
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
                    .bg(rgb(if active { p.accent_primary } else { p.bg_card }))
                    .text_xs()
                    .text_color(rgb(if active {
                        p.text_on_accent
                    } else {
                        p.text_secondary
                    }))
                    .on_click(cx.listener(move |this, _ev, _win, cx| {
                        this.active_tab = tab;
                        cx.notify();
                    }))
                    .child(label),
            );
        }
        bar
    }

    fn render_kpi_strip(&self, p: &ThemePalette) -> impl IntoElement {
        let online_count = self.snapshot.health.iter().filter(|h| h.online).count();
        let total_lag: u64 = self
            .snapshot
            .resources
            .iter()
            .fold(0u64, |acc, r| acc.saturating_add(r.consumer_lag));
        let crit_count = self
            .snapshot
            .alerts
            .iter()
            .filter(|a| a.severity == AlertSeverity::Critical)
            .count();
        let warn_count = self
            .snapshot
            .alerts
            .iter()
            .filter(|a| a.severity == AlertSeverity::Warn)
            .count();
        let sla_target = self
            .active_cluster()
            .map(|c| c.sla_target_pct)
            .unwrap_or(99.95);
        let region = self
            .active_cluster()
            .map(|c| c.region.as_str())
            .unwrap_or("local");

        let cards = [
            (
                "BROKERS ONLINE",
                format!("{online_count} / 4"),
                format!("TCP probe #{} ({region})", self.probe_count),
                if online_count == 4 {
                    p.status_ok
                } else {
                    p.status_warn
                },
            ),
            (
                "AGGREGATE CONSUMER LAG",
                format_tabular_u64(total_lag),
                format!("{} streams & queues tracked", self.snapshot.resources.len()),
                if total_lag >= self.thresholds.critical_lag {
                    p.status_crit
                } else {
                    p.status_ok
                },
            ),
            (
                "ACTIVE LAG ALERTS",
                format!("{crit_count} CRIT / {warn_count} WARN"),
                format!(
                    "Thresholds: {} / {}",
                    format_tabular_u64(self.thresholds.warn_lag),
                    format_tabular_u64(self.thresholds.critical_lag)
                ),
                if crit_count > 0 {
                    p.status_crit
                } else if warn_count > 0 {
                    p.status_warn
                } else {
                    p.status_ok
                },
            ),
            (
                "CLUSTER SLA TARGET",
                format!("{sla_target:.2}%"),
                "Zero-mutation read-only inspection".to_string(),
                p.accent_primary,
            ),
        ];

        let mut row = div().flex().flex_row().gap_3();
        for (title, value, subtitle, accent) in cards {
            row = row.child(
                div()
                    .flex_1()
                    .p_3()
                    .rounded_sm()
                    .bg(rgb(p.bg_surface))
                    .border_1()
                    .border_color(rgb(p.border_hairline))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().text_color(rgb(p.text_muted)).child(title))
                    .child(div().text_base().text_color(rgb(accent)).child(value))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child(subtitle),
                    ),
            );
        }
        row
    }

    fn render_banners(&self, p: &ThemePalette, cx: &mut Context<Self>) -> impl IntoElement {
        let mut stack = div().flex().flex_col().gap_2();
        if self.show_onboarding {
            stack = stack.child(
                div()
                    .px_3()
                    .py_2()
                    .rounded_sm()
                    .bg(rgb(p.accent_soft_bg))
                    .border_1()
                    .border_color(rgb(p.accent_primary))
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(p.text_primary))
                            .child("Enterprise Read-Only Mode: Switch clusters in the header, inspect broker lag with zero mutations, and toggle POPIA/GDPR payload redaction."),
                    )
                    .child(
                        div()
                            .id("dismiss-onboarding")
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
                                this.show_onboarding = false;
                                cx.notify();
                            }))
                            .child("Dismiss"),
                    ),
            );
        }

        let online_count = self.snapshot.health.iter().filter(|h| h.online).count();
        if online_count == 0 {
            stack = stack.child(
                div()
                    .px_3()
                    .py_2()
                    .rounded_sm()
                    .bg(rgb(p.bg_surface))
                    .border_1()
                    .border_color(rgb(p.status_warn))
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(p.status_warn))
                            .child("TCP Probe Notice: 0/4 local broker sockets responded. Set VIGIL_KAFKA_ADDR, VIGIL_REDIS_ADDR, VIGIL_RABBITMQ_ADDR, or VIGIL_MONGO_ADDR and retry."),
                    )
                    .child(
                        div()
                            .id("retry-probes-banner")
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .cursor_pointer()
                            .bg(rgb(p.bg_card))
                            .border_1()
                            .border_color(rgb(p.status_warn))
                            .text_xs()
                            .text_color(rgb(p.text_primary))
                            .on_click(cx.listener(|this, _ev, _win, cx| {
                                this.refresh();
                                cx.notify();
                            }))
                            .child("Retry Probes"),
                    ),
            );
        }
        stack
    }

    fn render_broker_health_grid(&self, p: &ThemePalette) -> impl IntoElement {
        let mut row = div().flex().flex_row().gap_3();
        for h in &self.snapshot.health {
            let status_color = if h.online { p.status_ok } else { p.status_warn };
            let rtt_label = match h.latency_ms {
                Some(ms) => format!("{ms} ms RTT"),
                None => "No TCP reply".to_string(),
            };
            row = row.child(
                div()
                    .flex_1()
                    .p_3()
                    .rounded_sm()
                    .bg(rgb(p.bg_card))
                    .border_1()
                    .border_color(rgb(p.border_hairline))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_2()
                                    .items_center()
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(p.text_primary))
                                            .child(h.kind.label()),
                                    )
                                    .child(
                                        div()
                                            .px_1()
                                            .rounded_sm()
                                            .bg(rgb(p.bg_elevated))
                                            .text_xs()
                                            .text_color(rgb(p.text_muted))
                                            .child(h.protocol.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .rounded_sm()
                                    .bg(rgb(status_color))
                                    .text_xs()
                                    .text_color(rgb(p.text_on_status))
                                    .child(if h.online { "UP" } else { "OFFLINE" }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(p.text_muted))
                                    .child(h.endpoint.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(status_color))
                                    .child(rtt_label),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(p.text_secondary))
                            .child(h.detail.clone()),
                    ),
            );
        }
        row
    }
}

impl Render for VigilWorkspace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.theme.palette();

        let main_view = match self.active_tab {
            VigilTab::Overview => self
                .render_resource_inspector(None, &p, cx)
                .into_any_element(),
            VigilTab::Kafka => self
                .render_resource_inspector(Some(BrokerKind::Kafka), &p, cx)
                .into_any_element(),
            VigilTab::Redis => self
                .render_resource_inspector(Some(BrokerKind::Redis), &p, cx)
                .into_any_element(),
            VigilTab::RabbitMq => self
                .render_resource_inspector(Some(BrokerKind::RabbitMq), &p, cx)
                .into_any_element(),
            VigilTab::MongoDb => self
                .render_resource_inspector(Some(BrokerKind::MongoDb), &p, cx)
                .into_any_element(),
            VigilTab::LagAlerts => self.render_alerts_panel(&p).into_any_element(),
            VigilTab::ChronoTrace => {
                render_chronotrace_panel(&self.chronotrace, &p).into_any_element()
            }
            VigilTab::Settings => self.render_settings_panel(&p, cx).into_any_element(),
        };

        let mut content = div()
            .flex_1()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(self.render_kpi_strip(&p))
            .child(self.render_banners(&p, cx))
            .child(self.render_broker_health_grid(&p));

        if self.show_shortcuts {
            content = content.child(self.render_shortcuts_overlay(&p, cx));
        }

        content = content
            .child(main_view)
            .child(self.render_payload_viewer(&p, cx));

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(p.bg_base))
            .text_color(rgb(p.text_primary))
            .child(self.render_header(&p, cx))
            .child(self.render_tabs(&p, cx))
            .child(content)
            .child(
                div()
                    .px_4()
                    .py_2()
                    .bg(rgb(p.bg_surface))
                    .border_t_1()
                    .border_color(rgb(p.border_hairline))
                    .flex()
                    .flex_row()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child(self.status_line.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child(format!("Theme: {} | MIT License", self.theme.label())),
                    ),
            )
    }
}
