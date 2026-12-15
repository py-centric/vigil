use std::process::Command;

/// Container engine detection
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Engine {
    Docker,
    Podman,
    None,
}

fn probe_cli(binary: &str) -> bool {
    Command::new(binary)
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success())
}

pub fn detect_engine() -> Engine {
    if probe_cli("podman") {
        Engine::Podman
    } else if probe_cli("docker") {
        Engine::Docker
    } else {
        Engine::None
    }
}
