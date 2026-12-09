use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const SETTINGS_YAML: &str =
    "/Users/Shared/Riot Games/Metadata/league_of_legends.live/league_of_legends.live.product_settings.yaml";
const DEFAULT_APP: &str = "/Applications/League of Legends.app";

/// En macOS el `lockfile` está dentro del paquete .app, en Contents/LoL.
pub fn install_dirs() -> Vec<PathBuf> {
    super::install_path(Path::new(SETTINGS_YAML))
        .into_iter()
        .chain([DEFAULT_APP.to_string()])
        .map(|p| {
            let p = PathBuf::from(p);
            if p.extension().is_some_and(|e| e == "app") { p.join("Contents/LoL") } else { p }
        })
        .collect()
}

pub fn client_running(pid: u32) -> bool {
    // `ps -p` termina con error si el proceso no existe; si no se puede ejecutar, se asume vivo.
    Command::new("ps")
        .args(["-p", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_or(true, |s| s.success())
}
