//! Conexión con la API local del cliente (LCU): espera el lockfile, escucha eventos y actúa.
use crate::{autopilot, platform, set_notice, set_status, Shared};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use futures_util::{SinkExt, StreamExt};
use reqwest::{header, Method};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::atomic::Ordering,
    time::Duration,
};
use tauri::{AppHandle, Manager};
use tokio::time::{sleep, sleep_until, Instant};
use tokio_tungstenite::{
    connect_async_tls_with_config,
    tungstenite::{client::IntoClientRequest, Message},
    Connector,
};

const EVENTS: [&str; 3] = [
    "OnJsonApiEvent_lol-gameflow_v1_gameflow-phase",
    "OnJsonApiEvent_lol-matchmaking_v1_ready-check",
    "OnJsonApiEvent_lol-champ-select_v1_session",
];

type Res<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// Carpeta de LoL: la elegida en ajustes o la primera que exista de las conocidas en este sistema.
pub fn league_dir(custom: &str) -> PathBuf {
    if !custom.trim().is_empty() {
        return custom.trim().into();
    }
    let dirs = platform::install_dirs();
    dirs.iter().find(|d| d.is_dir()).or(dirs.first()).cloned().unwrap_or_default()
}

/// lockfile = "LeagueClient:pid:puerto:clave:https" → (pid, puerto, clave)
fn parse_lock(s: &str) -> Option<(u32, u16, String)> {
    let p: Vec<&str> = s.trim().split(':').collect();
    Some((p.get(1)?.parse().ok()?, p.get(2)?.parse().ok()?, p.get(3)?.to_string()))
}

/// Un lockfile que quedó de un cliente cerrado de golpe se ignora hasta que el cliente lo reescriba.
fn read_lock(dir: &Path) -> Option<(u16, String)> {
    let (pid, port, pass) = parse_lock(&std::fs::read_to_string(dir.join("lockfile")).ok()?)?;
    platform::client_running(pid).then_some((port, pass))
}

/// Bucle principal: sin LoL abierto solo espera eventos del sistema de archivos (0 % CPU).
pub async fn run(app: AppHandle) {
    let dir = league_dir(&app.state::<Shared>().cfg().league_dir);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let watcher = notify::recommended_watcher(move |_| {
        let _ = tx.send(());
    })
    .and_then(|mut w| {
        notify::Watcher::watch(&mut w, &dir, notify::RecursiveMode::NonRecursive)?;
        Ok(w)
    });
    let Ok(_watcher) = watcher else {
        set_status(&app, "no_dir", false);
        return;
    };
    set_status(&app, "waiting", false);
    loop {
        while rx.try_recv().is_ok() {}
        if let Some((port, pass)) = read_lock(&dir) {
            let result = session(&app, port, &pass).await;
            set_status(&app, "waiting", false);
            if result.is_err() {
                // El cliente escribe el lockfile antes de abrir el puerto: se reintenta mientras siga abierto.
                tokio::select! { _ = rx.recv() => {}, _ = sleep(Duration::from_secs(5)) => {} }
                continue;
            }
        }
        if rx.recv().await.is_none() {
            return;
        }
    }
}

struct Lcu {
    http: reqwest::Client,
    base: String,
    /// Solo en depuración: archivo donde se guardan los eventos y cada llamada con su respuesta.
    log: Option<PathBuf>,
}

impl Lcu {
    /// None si falla la llamada o responde con error.
    async fn call(&self, method: Method, path: &str, body: Option<Value>) -> Option<Value> {
        let mut rq = self.http.request(method.clone(), format!("{}{}", self.base, path));
        if let Some(b) = &body {
            rq = rq.json(b);
        }
        let r = rq.send().await.ok()?;
        let status = r.status();
        let text = r.text().await.unwrap_or_default();
        if let Some(log) = &self.log {
            let resp: String = text.chars().take(300).collect();
            append_log(log, &json!({ "rest": format!("{method} {path}"), "body": body, "status": status.as_u16(), "resp": resp }).to_string());
        }
        if !status.is_success() {
            return None;
        }
        Some(serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    async fn get(&self, path: &str) -> Option<Value> {
        self.call(Method::GET, path, None).await
    }

    async fn ids(&self, path: &str) -> Vec<i64> {
        self.get(path)
            .await
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default()
    }
}

/// Estado de una selección de campeón; se reinicia al salir de ella.
#[derive(Default)]
struct Draft {
    tried: Option<(i64, bool)>,
    /// Lo último que marcó Listo; si sigue marcado, no lo cambiaste a mano.
    marked: Option<i64>,
    lock_at: Option<Instant>,
    runes_for: Option<i64>,
    chat_done: bool,
}

async fn session(app: &AppHandle, port: u16, pass: &str) -> Res<()> {
    let auth = format!("Basic {}", B64.encode(format!("riot:{pass}")));
    // shortcut: el certificado de la LCU es propio de Riot; se acepta cualquiera solo porque la conexión es a 127.0.0.1. Fijar riotgames.pem si cambia.
    let tls = native_tls::TlsConnector::builder()
        .danger_accept_invalid_certs(true)
        .danger_accept_invalid_hostnames(true)
        .build()?;
    let mut headers = header::HeaderMap::new();
    headers.insert(header::AUTHORIZATION, auth.parse()?);
    let lcu = Lcu {
        http: reqwest::Client::builder()
            .use_preconfigured_tls(tls.clone())
            .default_headers(headers)
            .timeout(Duration::from_secs(10))
            .build()?,
        base: format!("https://127.0.0.1:{port}"),
        log: if cfg!(debug_assertions) {
            app.path().app_log_dir().ok().map(|d| d.join("events.jsonl"))
        } else {
            None
        },
    };

    // Recién abierto, el cliente acepta la conexión antes de cargar sus módulos y descarta las suscripciones:
    // Listo quedaba conectado pero sin enterarse de nada. Se espera a que termine de cargar.
    let mut ready = false;
    for _ in 0..120 {
        ready = lcu.get("/plugin-manager/v1/status").await.is_some_and(|s| s["state"] == "PluginsInitialized");
        if ready {
            break;
        }
        sleep(Duration::from_secs(1)).await;
    }
    if !ready {
        return Err("el cliente no terminó de cargar".into());
    }

    let mut req = format!("wss://127.0.0.1:{port}/").into_client_request()?;
    req.headers_mut().insert(header::AUTHORIZATION, auth.parse()?);
    let (ws, _) = connect_async_tls_with_config(req, None, false, Some(Connector::NativeTls(tls))).await?;
    let (mut tx, mut rx) = ws.split();
    for e in EVENTS {
        tx.send(Message::text(format!(r#"[5,"{e}"]"#))).await?;
    }
    let mut draft = Draft::default();
    let phase = lcu.get("/lol-gameflow/v1/gameflow-phase").await.unwrap_or_default();
    on_phase(app, &mut draft, phase.as_str().unwrap_or(""));
    loop {
        let deadline = draft.lock_at;
        tokio::select! {
            m = rx.next() => match m {
                Some(Ok(Message::Text(t))) => on_event(app, &lcu, &mut draft, t.as_str()).await,
                Some(Ok(_)) => {}
                _ => return Ok(()),
            },
            _ = sleep_until(deadline.unwrap_or_else(Instant::now)), if deadline.is_some() => {
                draft.lock_at = None;
                lock_in(app, &lcu, draft.marked).await;
            }
        }
    }
}

async fn on_event(app: &AppHandle, lcu: &Lcu, draft: &mut Draft, text: &str) {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return };
    let ev = &v[2];
    let data = &ev["data"];
    let st = app.state::<Shared>();
    let paused = st.paused.load(Ordering::Relaxed);
    let cfg = st.cfg();

    match ev["uri"].as_str().unwrap_or("") {
        "/lol-gameflow/v1/gameflow-phase" => on_phase(app, draft, data.as_str().unwrap_or("")),
        "/lol-matchmaking/v1/ready-check" => {
            if !paused && cfg.accept && data["state"] == "InProgress" && data["playerResponse"] == "None" {
                lcu.call(Method::POST, "/lol-matchmaking/v1/ready-check/accept", None).await;
            }
        }
        "/lol-champ-select/v1/session" => {
            if let Some(log) = &lcu.log {
                append_log(log, text);
            }
            if paused || ev["eventType"] == "Delete" {
                draft.lock_at = None;
                return;
            }
            champ_select(app, lcu, draft, data, &cfg).await;
        }
        _ => {}
    }
}

fn on_phase(app: &AppHandle, draft: &mut Draft, phase: &str) {
    let key = match phase {
        "ChampSelect" => "champ_select",
        "InProgress" | "Reconnect" => "in_game",
        "Matchmaking" | "ReadyCheck" => "searching",
        _ => "connected",
    };
    set_status(app, key, true);
    if phase != "ChampSelect" {
        *draft = Draft::default();
    }
}

async fn champ_select(app: &AppHandle, lcu: &Lcu, draft: &mut Draft, s: &Value, cfg: &autopilot::Config) {
    draft.lock_at = None;
    // En ARAM no hay acciones tuyas: no se escribe nada.
    if cfg.chat && !draft.chat_done && autopilot::my_move(s).is_some() {
        draft.chat_done = send_chat(lcu, s, cfg).await;
    }
    if let Some(m) = autopilot::my_move(s).filter(|m| if m.ban { cfg.ban } else { cfg.pick }) {
        // Marca una vez por acción y estado; los bans solo en tu turno, el pick también antes (intención).
        let key = (m.id, m.in_progress);
        let coach = coach_choice(app, cfg, m.ban);
        let free = m.champion == 0 || autopilot::taken(s).contains(&m.champion);
        if free && draft.tried != Some(key) && (m.in_progress || !m.ban) {
            draft.tried = Some(key);
            if let Some(c) = pick_candidate(lcu, s, cfg, m.ban, coach).await {
                patch_action(lcu, m.id, json!({ "championId": c })).await;
                draft.marked = Some(c);
            }
        } else if let Some(c) = coach.filter(|&c| c != m.champion && m.champion != 0 && draft.marked == Some(m.champion) && (m.in_progress || !m.ban)) {
            // L Coach cambió de recomendación (un rival eligió) y lo marcado es de Listo: se sigue a L Coach.
            if pick_candidate(lcu, s, cfg, m.ban, Some(c)).await == Some(c) {
                patch_action(lcu, m.id, json!({ "championId": c })).await;
                draft.marked = Some(c);
            }
        }
        if m.in_progress {
            draft.lock_at = autopilot::lock_in_ms(s).map(|ms| Instant::now() + Duration::from_millis(ms));
        }
    }
    if cfg.runes {
        if let Some(champ) = autopilot::my_locked_champion(s).filter(|&c| draft.runes_for != Some(c)) {
            draft.runes_for = Some(champ);
            apply_runes(app, lcu, champ, &autopilot::my_position(s)).await;
        }
    }
}

/// Lo de L Coach si se puede; si no, tus líneas.
async fn pick_candidate(lcu: &Lcu, s: &Value, cfg: &autopilot::Config, ban: bool, coach: Option<i64>) -> Option<i64> {
    let path = if ban { "bannable" } else { "pickable" };
    let available = lcu.ids(&format!("/lol-champ-select/v1/{path}-champion-ids")).await;
    let intents = autopilot::team_intents(s);
    let taken = autopilot::taken(s);
    let avoid = if ban { intents.clone() } else { taken.clone() };
    // Lo de L Coach tampoco puede ser lo que ya marcó un aliado ni un campeón ya baneado o elegido.
    let skip: Vec<i64> = intents.into_iter().chain(taken).collect();
    autopilot::follow(cfg, coach, &available, &skip)
        .or_else(|| autopilot::candidate(cfg, ban, &autopilot::my_position(s), &available, &avoid))
}

/// La recomendación de L Coach para este turno, si «Vincular con L Coach» está activado y es reciente.
fn coach_choice(app: &AppHandle, cfg: &autopilot::Config, ban: bool) -> Option<i64> {
    if !cfg.follow_coach {
        return None;
    }
    let path = app.path().local_data_dir().ok()?.join("pe.lcoach.app").join("pick.json");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64;
    autopilot::coach_choice(&std::fs::read_to_string(path).ok()?, now, ban)
}

async fn patch_action(lcu: &Lcu, id: i64, body: Value) -> Option<Value> {
    lcu.call(Method::PATCH, &format!("/lol-champ-select/v1/session/actions/{id}"), Some(body)).await
}

/// Quedan 5 s: bloquea lo que esté marcado (tu elección manual si cambiaste); si ya no se puede, tu siguiente opción.
/// Con «Vincular con L Coach», lo que marcó Listo cede ante la recomendación de L Coach; tu elección manual, no.
async fn lock_in(app: &AppHandle, lcu: &Lcu, marked: Option<i64>) {
    let st = app.state::<Shared>();
    if st.paused.load(Ordering::Relaxed) {
        return;
    }
    let cfg = st.cfg();
    let Some(s) = lcu.get("/lol-champ-select/v1/session").await else { return };
    let Some(m) = autopilot::my_move(&s).filter(|m| m.in_progress && if m.ban { cfg.ban } else { cfg.pick }) else {
        return;
    };
    let path = if m.ban { "bannable" } else { "pickable" };
    let available = lcu.ids(&format!("/lol-champ-select/v1/{path}-champion-ids")).await;
    let taken = autopilot::taken(&s);
    let hovered = (m.champion != 0 && autopilot::allowed(&available, m.champion) && !taken.contains(&m.champion)).then_some(m.champion);
    let coach = coach_choice(app, &cfg, m.ban).filter(|_| hovered.is_none() || hovered == marked);
    let skip: Vec<i64> = autopilot::team_intents(&s).into_iter().chain(taken).collect();
    let coach = autopilot::follow(&cfg, coach, &available, &skip);
    let champ = match coach.or(hovered) {
        Some(c) => Some(c),
        None => pick_candidate(lcu, &s, &cfg, m.ban, None).await,
    };
    // Sin candidato no se bloquea nada: mejor que meterte con un campeón que no juegas.
    if let Some(c) = champ {
        patch_action(lcu, m.id, json!({ "championId": c, "completed": true })).await;
    }
}

/// El chat de la selección aparece unos segundos después: hasta que exista se reintenta en cada evento.
/// Devuelve true en cuanto hay chat, salga o no el mensaje, para no escribir dos veces.
async fn send_chat(lcu: &Lcu, s: &Value, cfg: &autopilot::Config) -> bool {
    let room = lcu.get("/lol-chat/v1/conversations").await.and_then(|c| {
        c.as_array()?.iter().find(|c| c["type"] == "championSelect")?["id"].as_str().map(String::from)
    });
    let Some(room) = room else { return false };
    // Nombres en el idioma del cliente.
    let names: HashMap<i64, String> = lcu
        .get("/lol-game-data/assets/v1/champion-summary.json")
        .await
        .and_then(|v| {
            let list = v.as_array()?.iter();
            Some(list.filter_map(|c| Some((c["id"].as_i64()?, c["name"].as_str()?.to_string()))).collect())
        })
        .unwrap_or_default();
    let text = autopilot::chat_message(cfg, &autopilot::my_position(s), autopilot::has_ban(s), |id| names.get(&id).cloned());
    if !text.is_empty() {
        let body = json!({ "body": text, "type": "chat" });
        lcu.call(Method::POST, &format!("/lol-chat/v1/conversations/{room}/messages"), Some(body)).await;
    }
    true
}

async fn apply_runes(app: &AppHandle, lcu: &Lcu, champ: i64, position: &str) {
    let map = lcu.get("/lol-gameflow/v1/session").await.and_then(|g| g["map"]["id"].as_i64()).unwrap_or(11);
    let pos = if position.is_empty() { "NONE" } else { position };
    let Some(body) = lcu
        .get(&format!("/lol-perks/v1/recommended-pages/champion/{champ}/position/{pos}/map/{map}"))
        .await
        .and_then(|r| autopilot::page_from_recommended(&r))
    else {
        return;
    };
    let pages = lcu.get("/lol-perks/v1/pages").await.unwrap_or(Value::Null);
    if let Some(id) = autopilot::own_page_id(&pages) {
        lcu.call(Method::DELETE, &format!("/lol-perks/v1/pages/{id}"), None).await;
    }
    if lcu.call(Method::POST, "/lol-perks/v1/pages", Some(body)).await.is_some() {
        set_notice(app, "");
    } else {
        set_notice(app, "runes_full");
    }
}

/// Solo en desarrollo: guarda eventos y respuestas para sacar fixtures y depurar.
fn append_log(path: &Path, line: &str) {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lockfile_parses_pid_port_and_password() {
        assert_eq!(parse_lock("LeagueClient:12612:51234:abc_XYZ-1:https\n"), Some((12612, 51234, "abc_XYZ-1".into())));
        assert_eq!(parse_lock(""), None);
        assert_eq!(parse_lock("LeagueClient:1:noport:x:https"), None);
    }
}
