#![forbid(unsafe_code)]
//! Native GPUI desktop companion entrypoint for Vigil (`vigil-gpui`).

use gpui::{App, Bounds, WindowBounds, WindowOptions, prelude::*, px, size};
use gpui_platform::application;

use vigil_gpui::brokers::BrokerEndpoints;
use vigil_gpui::ui::VigilWorkspace;

fn endpoints_from_env() -> BrokerEndpoints {
    let mut eps = BrokerEndpoints::default();
    if let Ok(v) = std::env::var("VIGIL_KAFKA_ADDR") {
        eps.kafka = v;
    }
    if let Ok(v) = std::env::var("VIGIL_REDIS_ADDR") {
        eps.redis = v;
    }
    if let Ok(v) = std::env::var("VIGIL_RABBITMQ_ADDR") {
        eps.rabbitmq = v;
    }
    if let Ok(v) = std::env::var("VIGIL_MONGO_ADDR") {
        eps.mongodb = v;
    }
    eps
}

fn main() {
    let endpoints = endpoints_from_env();
    application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1240.0), px(820.0)), cx);
        let eps = endpoints.clone();
        let _ = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_window, cx| cx.new(|_cx| VigilWorkspace::new(eps)),
        );
        cx.activate(true);
    });
}
