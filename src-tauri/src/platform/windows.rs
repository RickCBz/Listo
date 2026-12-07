use std::path::{Path, PathBuf};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, ERROR_ACCESS_DENIED, STILL_ACTIVE},
    System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
};

const SETTINGS_YAML: &str =
    r"C:\ProgramData\Riot Games\Metadata\league_of_legends.live\league_of_legends.live.product_settings.yaml";
const DEFAULT_DIR: &str = r"C:\Riot Games\League of Legends";

/// La que dice el instalador de Riot y la de por defecto.
pub fn install_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = super::install_path(Path::new(SETTINGS_YAML)).into_iter().map(PathBuf::from).collect();
    dirs.push(DEFAULT_DIR.into());
    dirs
}

pub fn client_running(pid: u32) -> bool {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            // Sin permiso para abrirlo igual existe; cualquier otro error es que ya no está.
            return GetLastError() == ERROR_ACCESS_DENIED;
        }
        let mut code = 0;
        let ok = GetExitCodeProcess(h, &mut code) != 0;
        CloseHandle(h);
        ok && code == STILL_ACTIVE as u32
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn detects_own_process_and_missing_one() {
        assert!(super::client_running(std::process::id()));
        // Windows no llega a pid tan altos.
        assert!(!super::client_running(u32::MAX - 3));
    }
}
