//! Decisiones de la selección de campeón, sin red, para poder probarlas.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::HashMap, fs, path::Path};

/// Se bloquea cuando quedan estos milisegundos en tu turno.
pub const LOCK_MARGIN_MS: i64 = 5000;
/// Única página de runas que la app toca.
pub const PAGE_NAME: &str = "Listo";

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Role {
    pub bans: Vec<i64>,
    pub picks: Vec<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    pub accept: bool,
    pub ban: bool,
    pub pick: bool,
    pub runes: bool,
    pub autostart: bool,
    /// Claves: top, jungle, middle, bottom, utility y any (respaldo para todos).
    pub roles: HashMap<String, Role>,
    /// Vacío = se detecta sola.
    pub league_dir: String,
    /// Al empezar la selección, avisa en el chat tu rol y tus opciones.
    pub chat: bool,
    pub chat_greeting: String,
    /// es, en o pt. Vacío = el del sistema.
    pub lang: String,
    /// small, medium o large. Vacío = según la pantalla.
    pub window_size: String,
    /// Prueba: elige y banea lo que recomienda Coach (pick.json) en lugar de tus líneas.
    pub follow_coach: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            accept: true,
            ban: true,
            pick: true,
            runes: true,
            autostart: true,
            roles: HashMap::new(),
            league_dir: String::new(),
            chat: false,
            chat_greeting: "Hola, soy Listo.".into(),
            lang: String::new(),
            window_size: String::new(),
            follow_coach: false,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Move {
    pub id: i64,
    pub ban: bool,
    pub champion: i64,
    pub in_progress: bool,
}

fn me(s: &Value) -> &Value {
    &s["localPlayerCellId"]
}

fn actions(s: &Value) -> impl Iterator<Item = &Value> {
    s["actions"].as_array().into_iter().flatten().filter_map(Value::as_array).flatten()
}

fn my_actions(s: &Value) -> impl Iterator<Item = &Value> {
    actions(s).filter(move |a| !me(s).is_null() && &a["actorCellId"] == me(s))
}

/// En partidas a ciegas no hay bans.
pub fn has_ban(s: &Value) -> bool {
    my_actions(s).any(|a| a["type"] == "ban")
}

fn my_seat(s: &Value) -> Option<&Value> {
    s["myTeam"].as_array()?.iter().find(|p| &p["cellId"] == me(s))
}

/// Tu acción pendiente: la que está en curso; si no hay, tu pick futuro (para declarar intención).
pub fn my_move(s: &Value) -> Option<Move> {
    // En PLANNING el cliente marca los bans como "en curso", pero aún no se puede banear ni bloquear.
    let planning = s["timer"]["phase"] == "PLANNING";
    let now = |a: &Value| a["isInProgress"] == true && !planning;
    let pending: Vec<&Value> = my_actions(s)
        .filter(|a| a["completed"] == false && (a["type"] == "ban" || a["type"] == "pick"))
        .collect();
    let a = *pending
        .iter()
        .find(|a| now(a))
        .or_else(|| pending.iter().find(|a| a["type"] == "pick"))?;
    Some(Move {
        id: a["id"].as_i64()?,
        ban: a["type"] == "ban",
        champion: a["championId"].as_i64().unwrap_or(0),
        in_progress: now(a),
    })
}

/// top, jungle, middle, bottom, utility, o "" en partidas a ciegas.
pub fn my_position(s: &Value) -> String {
    my_seat(s)
        .and_then(|p| p["assignedPosition"].as_str())
        .unwrap_or("")
        .to_lowercase()
}

/// No se banea: lo que tus compañeros marcaron o eligieron, ni lo que otro ya baneó o está por banear.
pub fn team_intents(s: &Value) -> Vec<i64> {
    let team = s["myTeam"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| &p["cellId"] != me(s))
        .flat_map(|p| [p["championPickIntent"].as_i64(), p["championId"].as_i64()]);
    let bans = actions(s)
        .filter(|a| a["type"] == "ban" && &a["actorCellId"] != me(s))
        .map(|a| a["championId"].as_i64());
    team.chain(bans).flatten().filter(|&c| c > 0).collect()
}

/// Ya baneados o bloqueados por cualquiera. pickable-champion-ids son tus campeones y los sigue listando.
pub fn taken(s: &Value) -> Vec<i64> {
    actions(s)
        .filter(|a| a["completed"] == true)
        .filter_map(|a| a["championId"].as_i64())
        .filter(|&c| c > 0)
        .collect()
}

/// El cliente responde [-1] a bannable-champion-ids cuando se puede banear cualquiera.
pub fn allowed(available: &[i64], c: i64) -> bool {
    available == [-1] || available.contains(&c)
}

/// Primer campeón de tu lista del rol, y luego de "any", que esté disponible.
pub fn candidate(cfg: &Config, ban: bool, position: &str, available: &[i64], avoid: &[i64]) -> Option<i64> {
    [position, "any"]
        .iter()
        .filter_map(|r| cfg.roles.get(*r))
        .flat_map(|r| if ban { &r.bans } else { &r.picks })
        .copied()
        .find(|&c| allowed(available, c) && !avoid.contains(&c))
}

/// Una recomendación de Coach más vieja que esto no cuenta: Coach la renueva cada segundo.
pub const COACH_FRESH_MS: u64 = 20_000;

/// Lo que recomienda Coach en su pick.json: `ban` o `champion`, según el turno, si el archivo está fresco.
pub fn coach_choice(json: &str, now_ms: u64, ban: bool) -> Option<i64> {
    let v: Value = serde_json::from_str(json).ok()?;
    let at = v["at"].as_u64()?;
    if now_ms.saturating_sub(at) >= COACH_FRESH_MS {
        return None;
    }
    v[if ban { "ban" } else { "champion" }].as_i64().filter(|&c| c > 0)
}

/// Lo mismo, leyendo el archivo: `pe.lcoach.app` es la carpeta de cuando Coach se llamaba L Coach.
pub fn coach_file(data: &Path, now_ms: u64, ban: bool) -> Option<i64> {
    ["pe.coach.app", "pe.lcoach.app"].iter().find_map(|dir| {
        coach_choice(&fs::read_to_string(data.join(dir).join("pick.json")).ok()?, now_ms, ban)
    })
}

/// El campeón de Coach, si está activado, disponible y ningún aliado lo marcó o eligió.
pub fn follow(cfg: &Config, coach: Option<i64>, available: &[i64], intents: &[i64]) -> Option<i64> {
    coach.filter(|&c| cfg.follow_coach && allowed(available, c) && !intents.contains(&c))
}

const ROLE_KEYS: [&str; 5] = ["top", "jungle", "middle", "bottom", "utility"];

/// Frases del chat: "me tocó", "voy con", "baneo a", "si no", "o" y los roles en el orden de ROLE_KEYS.
fn chat_words(lang: &str) -> (&'static str, &'static str, &'static str, &'static str, &'static str, [&'static str; 5]) {
    match lang {
        "en" => ("I'm", "Going", "Banning", "if not", "or", ["Top", "Jungle", "Mid", "ADC", "Support"]),
        "pt" => ("Fiquei de", "Vou de", "Vou banir", "se não", "ou", ["Top", "Jungle", "Mid", "ADC", "Suporte"]),
        _ => ("Me tocó", "Voy con", "Baneo a", "si no", "o", ["Top", "Jungla", "Mid", "ADC", "Support"]),
    }
}

/// Mensaje para el chat de la selección: saludo, tu rol y tus opciones en orden.
pub fn chat_message(cfg: &Config, position: &str, with_bans: bool, name: impl Fn(i64) -> Option<String>) -> String {
    let (got, pick, ban, if_not, or, roles) = chat_words(&cfg.lang);
    let options = |ban: bool| {
        let mut ids: Vec<i64> = vec![];
        for r in [position, "any"].iter().filter_map(|r| cfg.roles.get(*r)) {
            for &c in if ban { &r.bans } else { &r.picks } {
                if !ids.contains(&c) {
                    ids.push(c);
                }
            }
        }
        ids.into_iter().filter_map(&name).take(3).collect::<Vec<_>>()
    };
    let sentence = |verb: &str, names: Vec<String>| {
        let (first, rest) = names.split_first()?;
        Some(match rest {
            [] => format!("{verb} {first}."),
            [a] => format!("{verb} {first}; {if_not}, {a}."),
            [a, b, ..] => format!("{verb} {first}; {if_not}, {a} {or} {b}."),
        })
    };
    let mut parts = vec![];
    let greeting = cfg.chat_greeting.trim();
    if !greeting.is_empty() {
        let end = if greeting.ends_with(['.', '!', '?', '…']) { "" } else { "." };
        parts.push(format!("{greeting}{end}"));
    }
    if let Some(i) = ROLE_KEYS.iter().position(|k| *k == position) {
        parts.push(format!("{got} {}.", roles[i]));
    }
    parts.extend(sentence(pick, options(false)));
    if with_bans {
        parts.extend(sentence(ban, options(true)));
    }
    parts.join(" ")
}

/// Milisegundos hasta bloquear: cuando queden LOCK_MARGIN_MS en el turno.
pub fn lock_in_ms(s: &Value) -> Option<u64> {
    let t = &s["timer"];
    if t["isInfinite"] == true {
        return None;
    }
    Some((t["adjustedTimeLeftInPhase"].as_i64()? - LOCK_MARGIN_MS).max(0) as u64)
}

/// Tu campeón ya bloqueado (sigue los intercambios con compañeros).
pub fn my_locked_champion(s: &Value) -> Option<i64> {
    if !my_actions(s).any(|a| a["type"] == "pick" && a["completed"] == true) {
        return None;
    }
    my_seat(s)?["championId"].as_i64().filter(|&c| c > 0)
}

/// La página que maneja la app: solo la que se llama exactamente PAGE_NAME.
pub fn own_page_id(pages: &Value) -> Option<i64> {
    pages
        .as_array()?
        .iter()
        .find(|p| p["name"] == PAGE_NAME && p["isDeletable"] == true)?["id"]
        .as_i64()
}

/// Cuerpo para crear la página desde la primera recomendación de Riot.
pub fn page_from_recommended(recs: &Value) -> Option<Value> {
    let r = recs.as_array()?.first()?;
    let perks: Vec<i64> = r["perks"].as_array()?.iter().filter_map(|p| p["id"].as_i64()).collect();
    if perks.len() != 9 {
        return None;
    }
    Some(json!({
        "name": PAGE_NAME,
        "primaryStyleId": r["primaryPerkStyleId"],
        "subStyleId": r["secondaryPerkStyleId"],
        "selectedPerkIds": perks,
        "current": true,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(id: i64, cell: i64, kind: &str, champ: i64, done: bool, now: bool) -> Value {
        json!({"id": id, "actorCellId": cell, "type": kind, "championId": champ, "completed": done, "isInProgress": now})
    }

    fn session(actions: Value, team: Value) -> Value {
        json!({
            "localPlayerCellId": 2,
            "actions": actions,
            "myTeam": team,
            "timer": {"adjustedTimeLeftInPhase": 27000, "isInfinite": false, "phase": "BAN_PICK"}
        })
    }

    fn team() -> Value {
        json!([
            {"cellId": 1, "assignedPosition": "jungle", "championPickIntent": 64, "championId": 0},
            {"cellId": 2, "assignedPosition": "top", "championPickIntent": 0, "championId": 0}
        ])
    }

    fn cfg() -> Config {
        let mut c = Config::default();
        c.roles.insert("top".into(), Role { bans: vec![64, 157], picks: vec![86, 122] });
        c.roles.insert("any".into(), Role { bans: vec![], picks: vec![1] });
        c
    }

    #[test]
    fn ban_in_progress_skips_teammate_hover() {
        let s = session(json!([[action(10, 2, "ban", 0, false, true), action(11, 1, "ban", 0, false, true)]]), team());
        let m = my_move(&s).unwrap();
        assert_eq!(m, Move { id: 10, ban: true, champion: 0, in_progress: true });
        // 64 lo marcó el jungla
        assert_eq!(candidate(&cfg(), true, &my_position(&s), &[64, 157], &team_intents(&s)), Some(157));
    }

    #[test]
    fn ban_list_minus_one_means_any() {
        // Partida real: en la fase de bans el cliente respondió [-1] y Fizz (105) no se baneaba.
        let mut c = Config::default();
        c.roles.insert("middle".into(), Role { bans: vec![105], picks: vec![61] });
        assert_eq!(candidate(&c, true, "middle", &[-1], &[]), Some(105));
        assert_eq!(candidate(&c, true, "middle", &[-1], &[105]), None);
        assert_eq!(candidate(&c, false, "middle", &[-1, 7], &[]), None, "solo [-1] exacto vale como todos");
    }

    #[test]
    fn ban_skips_what_a_teammate_bans_or_hovers() {
        let s = session(
            json!([[action(10, 2, "ban", 0, false, true), action(11, 1, "ban", 64, false, true), action(12, 3, "ban", 157, true, false)]]),
            json!([{"cellId": 2, "assignedPosition": "top"}]),
        );
        let avoid = team_intents(&s);
        assert!(avoid.contains(&64) && avoid.contains(&157));
        let mut c = cfg();
        c.roles.insert("top".into(), Role { bans: vec![64, 157, 24], picks: vec![] });
        assert_eq!(candidate(&c, true, "top", &[-1], &avoid), Some(24));
    }

    #[test]
    fn chat_message_lists_role_picks_and_bans() {
        let mut c = Config::default();
        c.roles.insert("middle".into(), Role { bans: vec![105, 238], picks: vec![61, 134, 103] });
        c.roles.insert("any".into(), Role { bans: vec![], picks: vec![61, 99] });
        let names = |id: i64| {
            [(61, "Orianna"), (134, "Syndra"), (103, "Ahri"), (105, "Fizz"), (238, "Zed"), (99, "Lux")]
                .iter()
                .find(|(i, _)| *i == id)
                .map(|(_, n)| n.to_string())
        };
        assert_eq!(
            chat_message(&c, "middle", true, names),
            "Hola, soy Listo. Me tocó Mid. Voy con Orianna; si no, Syndra o Ahri. Baneo a Fizz; si no, Zed."
        );
        // A ciegas: sin rol ni bans, usa "Todos".
        assert_eq!(chat_message(&c, "", false, names), "Hola, soy Listo. Voy con Orianna; si no, Lux.");
        c.chat_greeting = "  ¡Buenas!  ".into();
        assert_eq!(chat_message(&c, "top", true, names), "¡Buenas! Me tocó Top. Voy con Orianna; si no, Lux.");
        c.chat_greeting = "gg".into();
        assert!(chat_message(&c, "", false, names).starts_with("gg. "));
        c.lang = "en".into();
        assert_eq!(chat_message(&c, "middle", true, names), "gg. I'm Mid. Going Orianna; if not, Syndra or Ahri. Banning Fizz; if not, Zed.");
        c.lang = "pt".into();
        assert_eq!(chat_message(&c, "utility", false, names), "gg. Fiquei de Suporte. Vou de Orianna; se não, Lux.");
    }

    #[test]
    fn real_ban_phase_has_ban_and_blind_has_not() {
        assert!(has_ban(&fixture(include_str!("fixtures/draft-ban-phase.json"))));
        let blind = session(json!([[action(5, 2, "pick", 0, false, true)]]), json!([{"cellId": 2}]));
        assert!(!has_ban(&blind));
    }

    #[test]
    fn coach_choice_reads_fresh_file_only() {
        let file = r#"{"champion": 55, "ban": null, "role": "middle", "at": 100000}"#;
        assert_eq!(coach_choice(file, 110_000, false), Some(55));
        assert_eq!(coach_choice(file, 110_000, true), None, "sin ban recomendado");
        assert_eq!(coach_choice(r#"{"champion": null, "ban": 238, "at": 100000}"#, 100_500, true), Some(238));
        // Viejo (Coach se cerró o se colgó), roto o vacío: no cuenta.
        assert_eq!(coach_choice(file, 120_000, false), None);
        assert_eq!(coach_choice("{roto", 100_000, false), None);
        assert_eq!(coach_choice("", 100_000, false), None);
    }

    #[test]
    fn coach_file_is_read_with_its_new_and_old_name() {
        let base = std::env::temp_dir().join(format!("listo-coach-{}", std::process::id()));
        let put = |dir: &str, champion: i64, at: u64| {
            fs::create_dir_all(base.join(dir)).unwrap();
            fs::write(base.join(dir).join("pick.json"), json!({"champion": champion, "ban": null, "at": at}).to_string()).unwrap();
        };
        assert_eq!(coach_file(&base, 100_500, false), None, "sin Coach");
        put("pe.lcoach.app", 55, 100_000);
        assert_eq!(coach_file(&base, 100_500, false), Some(55), "L Coach, sin actualizar");
        put("pe.coach.app", 103, 100_000);
        assert_eq!(coach_file(&base, 100_500, false), Some(103), "manda el nuevo");
        put("pe.coach.app", 103, 10_000);
        assert_eq!(coach_file(&base, 100_500, false), Some(55), "el nuevo está viejo");
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn follows_coach_only_when_on_and_available() {
        let mut c = cfg();
        assert_eq!(follow(&c, Some(55), &[55, 122], &[]), None, "apagado por defecto");
        c.follow_coach = true;
        assert_eq!(follow(&c, Some(55), &[55, 122], &[]), Some(55));
        assert_eq!(follow(&c, Some(55), &[-1], &[]), Some(55), "[-1] = cualquiera");
        assert_eq!(follow(&c, Some(55), &[122], &[]), None, "no lo tengo o ya lo eligieron");
        assert_eq!(follow(&c, Some(55), &[55], &[55]), None, "lo marcó un aliado");
        assert_eq!(follow(&c, None, &[55], &[]), None);
    }

    #[test]
    fn old_config_does_not_follow_coach() {
        let c: Config = serde_json::from_str("{}").unwrap();
        assert!(!c.follow_coach);
    }

    #[test]
    fn pick_falls_back_to_next_then_any() {
        assert_eq!(candidate(&cfg(), false, "top", &[122, 1], &[]), Some(122));
        assert_eq!(candidate(&cfg(), false, "top", &[1], &[]), Some(1));
        assert_eq!(candidate(&cfg(), false, "top", &[99], &[]), None);
    }

    #[test]
    fn pick_skips_champion_taken_by_enemy_or_banned() {
        // Partida real: Yorick (83) primero y Cho'Gath (31) segundo; el rival bloqueó a Yorick y no se eligió nada,
        // porque pickable-champion-ids sigue listando lo ya elegido o baneado.
        let mut c = Config::default();
        c.roles.insert("top".into(), Role { bans: vec![], picks: vec![83, 31, 86] });
        let owned = [83, 31, 86];
        let s = session(
            json!([
                [action(1, 7, "ban", 86, true, false)],
                [action(20, 7, "pick", 83, true, false), action(21, 2, "pick", 83, false, true)]
            ]),
            team(),
        );
        let t = taken(&s);
        assert!(t.contains(&83) && t.contains(&86));
        assert_eq!(candidate(&c, false, "top", &owned, &t), Some(31));
        // Tu propio pick en curso (con Yorick marcado) no cuenta como ocupado.
        let mine = session(json!([[action(21, 2, "pick", 83, false, true)]]), team());
        assert!(taken(&mine).is_empty());
    }

    #[test]
    fn blind_pick_uses_any() {
        let s = session(json!([[action(5, 2, "pick", 0, false, true)]]), json!([{"cellId": 2, "assignedPosition": ""}]));
        assert_eq!(my_position(&s), "");
        assert_eq!(candidate(&cfg(), false, &my_position(&s), &[86, 1], &[]), Some(1));
    }

    #[test]
    fn planning_returns_future_pick_not_ban() {
        let s = session(
            json!([[action(10, 2, "ban", 0, false, false)], [action(20, 2, "pick", 0, false, false)]]),
            team(),
        );
        assert_eq!(my_move(&s), Some(Move { id: 20, ban: false, champion: 0, in_progress: false }));
    }

    fn fixture(json: &str) -> Value {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn real_planning_phase_is_not_a_ban_turn() {
        // Partida real: en PLANNING el cliente marca los 10 bans como isInProgress, pero aún no se puede banear.
        let s = fixture(include_str!("fixtures/draft-planning.json"));
        assert_eq!(my_move(&s), Some(Move { id: 13, ban: false, champion: 0, in_progress: false }));
    }

    #[test]
    fn real_ban_phase_is_a_ban_turn() {
        let s = fixture(include_str!("fixtures/draft-ban-phase.json"));
        assert_eq!(my_move(&s), Some(Move { id: 1, ban: true, champion: 0, in_progress: true }));
        assert_eq!(my_position(&s), "middle");
    }

    #[test]
    fn manual_hover_is_kept() {
        let s = session(json!([[action(20, 2, "pick", 122, false, true)]]), team());
        assert_eq!(my_move(&s).unwrap().champion, 122);
    }

    #[test]
    fn done_or_aram_has_no_move() {
        let done = session(json!([[action(10, 2, "ban", 64, true, false), action(20, 2, "pick", 86, true, false)]]), team());
        assert_eq!(my_move(&done), None);
        let aram = session(json!([]), team());
        assert_eq!(my_move(&aram), None);
        assert_eq!(my_locked_champion(&aram), None);
    }

    #[test]
    fn locked_champion_follows_team_seat() {
        let s = session(
            json!([[action(20, 2, "pick", 86, true, false)]]),
            json!([{"cellId": 2, "championId": 122}]),
        );
        assert_eq!(my_locked_champion(&s), Some(122));
    }

    #[test]
    fn lock_timing() {
        let s = session(json!([]), team());
        assert_eq!(lock_in_ms(&s), Some(22000));
        let late = json!({"timer": {"adjustedTimeLeftInPhase": 3000, "isInfinite": false}});
        assert_eq!(lock_in_ms(&late), Some(0));
        let inf = json!({"timer": {"adjustedTimeLeftInPhase": 3000, "isInfinite": true}});
        assert_eq!(lock_in_ms(&inf), None);
    }

    #[test]
    fn only_own_rune_page_is_touched() {
        let pages = json!([
            {"id": 1, "name": "Mi Aphelios", "isDeletable": true},
            {"id": 2, "name": "listo", "isDeletable": true},
            {"id": 3, "name": "Listo", "isDeletable": true}
        ]);
        assert_eq!(own_page_id(&pages), Some(3));
        assert_eq!(own_page_id(&json!([{"id": 1, "name": "Otra", "isDeletable": true}])), None);
    }

    #[test]
    fn page_body_from_recommendation() {
        let perks: Vec<Value> = [8010, 9111, 9105, 8299, 8224, 8234, 5008, 5008, 5001].iter().map(|id| json!({"id": id})).collect();
        let recs = json!([{"primaryPerkStyleId": 8000, "secondaryPerkStyleId": 8200, "perks": perks}]);
        let body = page_from_recommended(&recs).unwrap();
        assert_eq!(body["name"], PAGE_NAME);
        assert_eq!(body["primaryStyleId"], 8000);
        assert_eq!(body["selectedPerkIds"].as_array().unwrap().len(), 9);
        assert_eq!(page_from_recommended(&json!([])), None);
    }
}
