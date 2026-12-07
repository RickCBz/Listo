//! Lo que cambia según el sistema: dónde está el cliente y cómo saber si sigue abierto.
//!
//! Cada sistema expone lo mismo:
//! - `install_dirs()`: carpetas donde puede aparecer el `lockfile`, de la más probable a la menos;
//! - `client_running(pid)`: si el proceso que escribió el `lockfile` sigue vivo.
use std::path::Path;

#[cfg_attr(target_os = "windows", path = "windows.rs")]
#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
mod os;

pub use os::{client_running, install_dirs};

/// `product_install_full_path` del archivo de ajustes que deja el instalador de Riot.
fn install_path(settings_yaml: &Path) -> Option<String> {
    parse_install_path(&std::fs::read_to_string(settings_yaml).ok()?)
}

fn parse_install_path(yaml: &str) -> Option<String> {
    yaml.lines().find_map(|l| {
        l.trim()
            .strip_prefix("product_install_full_path:")
            .map(|v| v.trim().trim_matches('"').to_string())
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_install_path_from_settings() {
        let yaml = "product_install_root: \"C:/\"\nproduct_install_full_path: \"C:/Riot Games/League of Legends\"\n";
        assert_eq!(super::parse_install_path(yaml).as_deref(), Some("C:/Riot Games/League of Legends"));
        assert_eq!(super::parse_install_path("otra: cosa"), None);
    }
}
