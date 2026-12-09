//! No hay cliente nativo para Linux: corre con Wine (Lutris, Bottles o a mano), así que todo esto es
//! «mejor esfuerzo». Si la carpeta no se detecta, el usuario la elige en los ajustes.
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Ejecutable que escribe el `lockfile`, en minúsculas.
const CLIENT_EXE: &[u8] = b"leagueclient.exe";
const SETTINGS_YAML: &str =
    "drive_c/ProgramData/Riot Games/Metadata/league_of_legends.live/league_of_legends.live.product_settings.yaml";
const DEFAULT_DIR: &str = "C:/Riot Games/League of Legends";

/// Prefijos de Wine más comunes: $WINEPREFIX, el de Lutris y el de Wine por defecto.
pub fn install_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let prefixes = std::env::var_os("WINEPREFIX")
        .map(PathBuf::from)
        .into_iter()
        .chain([home.join("Games/league-of-legends"), home.join(".wine")]);
    prefixes
        .flat_map(|prefix| {
            super::install_path(&prefix.join(SETTINGS_YAML))
                .into_iter()
                .chain([DEFAULT_DIR.to_string()])
                .filter_map(|p| wine_path(&prefix, &p))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// "C:/Riot Games/..." o "C:\Riot Games\..." dentro del prefijo. Otras unidades no se prueban.
fn wine_path(prefix: &Path, win: &str) -> Option<PathBuf> {
    let rest = win.strip_prefix("C:").or_else(|| win.strip_prefix("c:"))?;
    Some(prefix.join("drive_c").join(rest.replace('\\', "/").trim_start_matches('/')))
}

/// Bajo Wine el pid del `lockfile` es el de Windows y no existe aquí: se busca el proceso por nombre.
pub fn client_running(_pid: u32) -> bool {
    let Ok(procs) = fs::read_dir("/proc") else { return true };
    procs.flatten().any(|p| {
        fs::read(p.path().join("cmdline"))
            .is_ok_and(|c| c.to_ascii_lowercase().windows(CLIENT_EXE.len()).any(|w| w == CLIENT_EXE))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_windows_paths_into_the_prefix() {
        let p = Path::new("/home/a/Games/lol");
        let want = Some(PathBuf::from("/home/a/Games/lol/drive_c/Riot Games/League of Legends"));
        assert_eq!(wine_path(p, "C:/Riot Games/League of Legends"), want);
        assert_eq!(wine_path(p, r"c:\Riot Games\League of Legends"), want);
        assert_eq!(wine_path(p, "D:/Juegos/LoL"), None);
    }
}
