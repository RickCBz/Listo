mod autopilot;
mod lcu;
mod platform;

use autopilot::Config;
use serde::Serialize;
use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

const GRAY: [u8; 3] = [120, 120, 128];
const GREEN: [u8; 3] = [106, 241, 143];
const AMBER: [u8; 3] = [240, 180, 70];

pub struct Shared {
    cfg: Mutex<Config>,
    paused: AtomicBool,
    status: Mutex<Status>,
}

#[derive(Clone, Serialize, Default)]
pub struct Status {
    text: String,
    active: bool,
    paused: bool,
    notice: String,
}

impl Shared {
    pub fn cfg(&self) -> Config {
        self.cfg.lock().unwrap().clone()
    }
}

fn config_path(app: &AppHandle) -> Option<PathBuf> {
    Some(app.path().app_config_dir().ok()?.join("config.json"))
}

fn load_config(app: &AppHandle) -> Config {
    config_path(app)
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn apply_autostart(app: &AppHandle, on: bool) {
    // En desarrollo no se registra el exe de pruebas en el inicio de Windows.
    if cfg!(debug_assertions) {
        return;
    }
    let al = app.autolaunch();
    let _ = if on { al.enable() } else { al.disable() };
}

#[tauri::command]
fn get_config(state: State<Shared>) -> Config {
    state.cfg()
}

#[tauri::command]
fn set_config(app: AppHandle, state: State<Shared>, cfg: Config) -> Result<(), String> {
    let path = config_path(&app).ok_or("sin carpeta de configuración")?;
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    fs::write(&path, serde_json::to_string_pretty(&cfg).unwrap()).map_err(|e| e.to_string())?;
    apply_autostart(&app, cfg.autostart);
    let dir_changed = std::mem::replace(&mut *state.cfg.lock().unwrap(), cfg.clone()).league_dir != cfg.league_dir;
    if dir_changed {
        app.restart();
    }
    Ok(())
}

#[tauri::command]
fn get_status(state: State<Shared>) -> Status {
    state.status.lock().unwrap().clone()
}

/// Vista previa del mensaje del chat con los nombres que ya tiene la ventana.
#[tauri::command]
fn chat_preview(cfg: Config, position: String, names: HashMap<i64, String>) -> String {
    autopilot::chat_message(&cfg, &position, !position.is_empty(), |id| names.get(&id).cloned())
}

#[tauri::command]
fn detected_league_dir(state: State<Shared>) -> String {
    lcu::league_dir(&state.cfg().league_dir).display().to_string()
}

fn update_status(app: &AppHandle, f: impl FnOnce(&mut Status)) {
    let st = app.state::<Shared>();
    let s = {
        let mut s = st.status.lock().unwrap();
        f(&mut s);
        s.paused = st.paused.load(Ordering::Relaxed);
        s.clone()
    };
    if let Some(tray) = app.tray_by_id("main") {
        let color = if s.paused { AMBER } else if s.active { GREEN } else { GRAY };
        let _ = tray.set_icon(Some(mark(color)));
        let state = if s.paused { "En pausa" } else { &s.text };
        let _ = tray.set_tooltip(Some(format!("Listo · {state}")));
    }
    let _ = app.emit("status", s);
}

pub fn set_status(app: &AppHandle, text: &str, active: bool) {
    update_status(app, |s| {
        s.text = text.into();
        s.active = active;
    });
}

pub fn set_notice(app: &AppHandle, notice: &str) {
    update_status(app, |s| s.notice = notice.into());
}

/// Icono de bandeja: la marca de la app (app-icon.svg) en el color del estado, dibujada sin archivos.
fn mark(rgb: [u8; 3]) -> Image<'static> {
    const N: u32 = 32;
    let seg = |p: (f32, f32), a: (f32, f32), b: (f32, f32)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
    };
    let mut px = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            // Cuadrado redondeado (lado 28, radio 9) con el check recortado (trazo 3.2).
            let q = ((p.0 - 16.0).abs() - 5.0, (p.1 - 16.0).abs() - 5.0);
            let rect = q.0.max(0.0).hypot(q.1.max(0.0)) + q.0.max(q.1).min(0.0) - 9.0;
            let check = seg(p, (10.0, 16.5), (14.2, 20.7)).min(seg(p, (14.2, 20.7), (22.5, 11.5))) - 1.6;
            let alpha = (0.5 - rect).clamp(0.0, 1.0) * (0.5 + check).clamp(0.0, 1.0);
            px.extend_from_slice(&[rgb[0], rgb[1], rgb[2], (alpha * 255.0) as u8]);
        }
    }
    Image::new_owned(px, N, N)
}

/// La ventana solo existe mientras está abierta: al cerrarla se libera WebView2.
fn open_settings(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.set_focus();
        return;
    }
    let _ = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .title("Listo")
        .inner_size(440.0, 640.0)
        .resizable(false)
        .maximizable(false)
        .build();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| open_settings(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![get_config, set_config, get_status, detected_league_dir, chat_preview])
        .setup(|app| {
            // En macOS vive solo en la barra de menús, sin icono en el Dock.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let first_run = config_path(app.handle()).is_none_or(|p| !p.exists());
            let cfg = load_config(app.handle());
            apply_autostart(app.handle(), cfg.autostart);
            app.manage(Shared {
                cfg: Mutex::new(cfg),
                paused: AtomicBool::new(false),
                status: Mutex::new(Status::default()),
            });

            let open = MenuItem::with_id(app, "open", "Abrir ajustes", true, None::<&str>)?;
            let pause = MenuItem::with_id(app, "pause", "Pausar", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Salir", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &pause, &quit])?;
            TrayIconBuilder::with_id("main")
                .icon(mark(GRAY))
                .tooltip("Listo")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, e| match e.id.as_ref() {
                    "open" => open_settings(app),
                    "pause" => {
                        let paused = !app.state::<Shared>().paused.fetch_xor(true, Ordering::Relaxed);
                        let _ = pause.set_text(if paused { "Reanudar" } else { "Pausar" });
                        update_status(app, |_| {});
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        open_settings(tray.app_handle());
                    }
                })
                .build(app)?;

            tauri::async_runtime::spawn(lcu::run(app.handle().clone()));
            if first_run {
                open_settings(app.handle());
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error al iniciar Listo")
        .run(|_, e| {
            // Cerrar la ventana no cierra la app; solo "Salir" (con código) la termina.
            if let RunEvent::ExitRequested { code: None, api, .. } = e {
                api.prevent_exit();
            }
        });
}

#[cfg(test)]
mod tests {
    #[test]
    fn tray_mark_has_body_check_and_corners() {
        let img = super::mark([1, 2, 3]);
        let alpha = |x: u32, y: u32| img.rgba()[((y * 32 + x) * 4 + 3) as usize];
        assert_eq!(alpha(0, 0), 0, "esquina transparente");
        assert_eq!(alpha(6, 26), 255, "cuerpo opaco");
        assert_eq!(alpha(14, 20), 0, "check recortado");
    }
}
