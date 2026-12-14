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
    AppHandle, Emitter, LogicalSize, Manager, Monitor, RunEvent, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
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

/// Claves de TEXTS; se traducen al mostrarlas, así un cambio de idioma se ve al instante.
#[derive(Clone, Copy, Default)]
pub struct Status {
    key: &'static str,
    active: bool,
    notice: &'static str,
}

/// El estado ya traducido, tal como lo ven la ventana y la bandeja.
#[derive(Clone, Serialize)]
struct StatusView {
    text: &'static str,
    active: bool,
    paused: bool,
    notice: &'static str,
}

/// Textos de Rust en es, en y pt. Una clave vacía o desconocida da "".
const TEXTS: &[(&str, [&str; 3])] = &[
    ("open", ["Abrir ajustes", "Open settings", "Abrir configurações"]),
    ("pause", ["Pausar", "Pause", "Pausar"]),
    ("resume", ["Reanudar", "Resume", "Retomar"]),
    ("quit", ["Salir", "Quit", "Sair"]),
    ("paused", ["En pausa", "Paused", "Em pausa"]),
    ("no_dir", ["Falta la carpeta de LoL", "LoL folder missing", "Falta a pasta do LoL"]),
    ("waiting", ["Esperando a LoL", "Waiting for LoL", "Aguardando o LoL"]),
    ("connected", ["Conectado", "Connected", "Conectado"]),
    ("searching", ["Buscando partida", "Finding a match", "Procurando partida"]),
    ("champ_select", ["En selección de campeón", "In champion select", "Na seleção de campeões"]),
    ("in_game", ["En partida", "In game", "Em partida"]),
    (
        "runes_full",
        [
            "Runas: no hay espacio. Renombra una de tus páginas a «Listo».",
            "Runes: no free page. Rename one of your pages to “Listo”.",
            "Runas: sem espaço. Renomeie uma das suas páginas para “Listo”.",
        ],
    ),
];

fn t(lang: &str, key: &str) -> &'static str {
    let i = match lang {
        "en" => 1,
        "pt" => 2,
        _ => 0,
    };
    TEXTS.iter().find(|(k, _)| *k == key).map_or("", |(_, v)| v[i])
}

/// Idioma de Windows si la app lo tiene; si no, español.
fn system_lang() -> &'static str {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            safe fn GetUserDefaultUILanguage() -> u16;
        }
        // Los 10 bits bajos del LANGID son el idioma principal.
        match GetUserDefaultUILanguage() & 0x3ff {
            0x09 => return "en",
            0x16 => return "pt",
            _ => {}
        }
    }
    "es"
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
    let old = std::mem::replace(&mut *state.cfg.lock().unwrap(), cfg.clone());
    if old.lang != cfg.lang {
        refresh_tray(&app);
    }
    if old.window_size != cfg.window_size {
        if let Some(w) = app.get_webview_window("main") {
            fit_window(&w, &cfg.window_size);
        }
    }
    if old.league_dir != cfg.league_dir {
        app.restart();
    }
    Ok(())
}

#[tauri::command]
fn get_status(app: AppHandle) -> StatusView {
    status_view(&app)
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

fn status_view(app: &AppHandle) -> StatusView {
    let st = app.state::<Shared>();
    let s = *st.status.lock().unwrap();
    let paused = st.paused.load(Ordering::Relaxed);
    let cfg = st.cfg.lock().unwrap();
    let text = t(&cfg.lang, if paused { "paused" } else { s.key });
    StatusView { text, active: s.active, paused, notice: t(&cfg.lang, s.notice) }
}

fn update_status(app: &AppHandle, f: impl FnOnce(&mut Status)) {
    f(&mut app.state::<Shared>().status.lock().unwrap());
    let s = status_view(app);
    if let Some(tray) = app.tray_by_id("main") {
        let color = if s.paused { AMBER } else if s.active { GREEN } else { GRAY };
        let _ = tray.set_icon(Some(mark(color)));
        let _ = tray.set_tooltip(Some(format!("Listo · {}", s.text)));
    }
    let _ = app.emit("status", s);
}

/// `key` y `notice` son claves de TEXTS.
pub fn set_status(app: &AppHandle, key: &'static str, active: bool) {
    update_status(app, |s| {
        s.key = key;
        s.active = active;
    });
}

pub fn set_notice(app: &AppHandle, notice: &'static str) {
    update_status(app, |s| s.notice = notice);
}

/// Menú de la bandeja en el idioma elegido; se rehace al pausar y al cambiar de idioma.
fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let st = app.state::<Shared>();
    let lang = st.cfg().lang;
    let pause = if st.paused.load(Ordering::Relaxed) { "resume" } else { "pause" };
    let item = |id: &str, key: &str| MenuItem::with_id(app, id, t(&lang, key), true, None::<&str>);
    Menu::with_items(app, &[&item("open", "open")?, &item("pause", pause)?, &item("quit", "quit")?])
}

fn refresh_tray(app: &AppHandle) {
    if let (Some(tray), Ok(menu)) = (app.tray_by_id("main"), tray_menu(app)) {
        let _ = tray.set_menu(Some(menu));
    }
    update_status(app, |_| {});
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

/// Tamaño mediano en píxeles lógicos. Los otros escalan la página con el zoom, así el diseño no cambia.
const BASE: (f64, f64) = (440.0, 640.0);
/// Barra de título y bordes de Windows, en píxeles lógicos.
const CHROME: f64 = 40.0;
const SIZES: [(&str, f64); 3] = [("small", 0.9), ("medium", 1.0), ("large", 1.2)];

/// Zoom del tamaño elegido, achicado si la ventana no entra en el área de trabajo (ancho y alto lógicos).
fn fit_zoom(size: &str, w: f64, h: f64) -> f64 {
    let z = SIZES.iter().find(|s| s.0 == size).map_or(1.0, |s| s.1);
    z.min(w / BASE.0).min((h - CHROME) / BASE.1)
}

/// La primera vez: el tamaño más grande que ocupa hasta 3/4 de la pantalla; en pantallas chicas, el pequeño.
fn auto_size(w: f64, h: f64) -> &'static str {
    SIZES
        .iter()
        .rev()
        .find(|s| BASE.0 * s.1 <= w * 0.75 && BASE.1 * s.1 + CHROME <= h * 0.75)
        .map_or("small", |s| s.0)
}

/// Área de trabajo (sin la barra de tareas) en píxeles lógicos.
fn work_area(m: &Monitor) -> (f64, f64) {
    let s = m.work_area().size.to_logical::<f64>(m.scale_factor());
    (s.width, s.height)
}

/// Aplica el tamaño y deja la ventana centrada dentro del área de trabajo de su monitor.
fn fit_window(w: &WebviewWindow, size: &str) {
    let (aw, ah) = w.current_monitor().ok().flatten().map_or((f64::INFINITY, f64::INFINITY), |m| work_area(&m));
    let z = fit_zoom(size, aw, ah);
    let _ = w.set_size(LogicalSize::new(BASE.0 * z, BASE.1 * z));
    let _ = w.set_zoom(z);
    let _ = w.center();
}

/// La ventana solo existe mientras está abierta: al cerrarla se libera WebView2.
fn open_settings(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.set_focus();
        return;
    }
    // Se crea oculta para mostrarla ya con su tamaño y posición.
    // Sin el manejador de archivos soltados: en Windows se come el arrastrar del HTML (ordenar las listas).
    let built = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .disable_drag_drop_handler()
        .title("Listo")
        .resizable(false)
        .maximizable(false)
        .visible(false)
        .build();
    if let Ok(w) = built {
        fit_window(&w, &app.state::<Shared>().cfg().window_size);
        let _ = w.show();
        let _ = w.set_focus();
    }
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
            let mut cfg = load_config(app.handle());
            if cfg.lang.is_empty() {
                // Quien ya usaba la app la tenía en español: el idioma del sistema solo se toma la primera vez.
                cfg.lang = if first_run { system_lang() } else { "es" }.into();
            }
            if cfg.window_size.is_empty() {
                let monitor = app.primary_monitor().ok().flatten();
                cfg.window_size = monitor.map_or("medium", |m| {
                    let (w, h) = work_area(&m);
                    auto_size(w, h)
                }).into();
            }
            apply_autostart(app.handle(), cfg.autostart);
            app.manage(Shared {
                cfg: Mutex::new(cfg),
                paused: AtomicBool::new(false),
                status: Mutex::new(Status::default()),
            });

            TrayIconBuilder::with_id("main")
                .icon(mark(GRAY))
                .tooltip("Listo")
                .menu(&tray_menu(app.handle())?)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "open" => open_settings(app),
                    "pause" => {
                        app.state::<Shared>().paused.fetch_xor(true, Ordering::Relaxed);
                        refresh_tray(app);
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

    #[test]
    fn window_size_fits_the_screen() {
        // 1366×768 al 100 %: la barra de tareas deja 728 de alto.
        assert_eq!(super::auto_size(1366.0, 728.0), "small");
        assert_eq!(super::auto_size(1920.0, 1040.0), "medium");
        assert_eq!(super::auto_size(2560.0, 1400.0), "large");
        assert_eq!(super::fit_zoom("large", 1920.0, 1040.0), 1.2);
        // 1280×720 al 125 %: ni la pequeña entra, así que se achica hasta caber.
        let z = super::fit_zoom("small", 1024.0, 546.0);
        assert!(z < 0.9 && 640.0 * z + 40.0 <= 546.001);
    }

    #[test]
    fn texts_fall_back_to_spanish() {
        assert_eq!(super::t("pt", "quit"), "Sair");
        assert_eq!(super::t("fr", "quit"), "Salir");
        assert_eq!(super::t("en", ""), "");
    }
}
