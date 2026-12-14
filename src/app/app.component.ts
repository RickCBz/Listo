import { Component, ElementRef, OnDestroy, OnInit, computed, effect, signal, viewChild } from "@angular/core";
import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import { check, Update } from "@tauri-apps/plugin-updater";
import { LANGS, TEXTS } from "./i18n";
import { moved } from "./order";

interface Role {
  bans: number[];
  picks: number[];
}
interface Config {
  accept: boolean;
  ban: boolean;
  pick: boolean;
  runes: boolean;
  autostart: boolean;
  roles: Record<string, Role>;
  league_dir: string;
  chat: boolean;
  chat_greeting: string;
  lang: string;
  window_size: string;
  follow_coach: boolean;
}
interface Status {
  text: string;
  active: boolean;
  paused: boolean;
  notice: string;
}
interface Champ {
  id: number;
  name: string;
  icon: string;
}
interface UpdateState {
  state: "idle" | "checking" | "latest" | "available" | "downloading" | "error";
  version?: string;
  progress?: number;
}
type Kind = "bans" | "picks";
type Switch = "accept" | "ban" | "pick" | "follow_coach" | "runes" | "chat" | "autostart";

const DDRAGON = "https://ddragon.leagueoflegends.com";
/** Enlace de donación (Ko-fi). Vacío = el botón no se muestra. */
const DONATE_URL = "https://ko-fi.com/rickcb";
/** Landing de L Coach, la app hermana. */
const LCOACH_URL = "https://rickcbz.github.io/lcoach/";

const norm = (s: string) =>
  s.normalize("NFD").replace(/[̀-ͯ]/g, "").replace(/[^a-z0-9]/gi, "").toLowerCase();

@Component({
  selector: "app-root",
  templateUrl: "./app.component.html",
})
export class AppComponent implements OnInit, OnDestroy {
  readonly roles = ["top", "jungle", "middle", "bottom", "utility", "any"];
  readonly kinds: Kind[] = ["picks", "bans"];
  readonly switches: Switch[] = ["accept", "ban", "pick", "follow_coach", "runes", "chat", "autostart"];
  readonly slots = [0, 1, 2];
  /** "" = a ciegas: sin rol ni bans. */
  readonly previewRoles = [...this.roles.filter((r) => r !== "any"), ""];
  readonly langs = LANGS;
  readonly sizes = ["small", "medium", "large"] as const;
  readonly donateUrl = DONATE_URL;
  readonly year = new Date().getFullYear();

  tab = signal<"champs" | "options">("champs");
  config = signal<Config | null>(null);
  /** Textos del idioma guardado; uno desconocido cae en español. */
  t = computed(() => TEXTS[this.config()?.lang ?? "es"] ?? TEXTS["es"]);
  /** Idioma de los nombres de campeones; null hasta tener la config, para no descargarlos dos veces. */
  private ddragon = computed(() => (this.config() ? this.t().ddragon : null));
  status = signal<Status>({ text: "", active: false, paused: false, notice: "" });
  champs = signal<Champ[]>([]);
  champsError = signal(false);
  role = signal("top");
  picking = signal<{ kind: Kind; slot: number } | null>(null);
  /** El campeón que se está arrastrando y la casilla bajo el puntero ("picks0", "bans2"). */
  dragging = signal<{ kind: Kind; slot: number } | null>(null);
  over = signal<string | null>(null);
  query = signal("");
  dir = signal("");
  dirDetected = signal("");
  version = signal("");
  update = signal<UpdateState>({ state: "idle" });
  greeting = signal("");
  chatRole = signal("middle");
  chatPreview = signal("");
  private pending?: Update;

  /** Casilla que llena el buscador: la que tocaste o, si no, la siguiente libre (Elegir primero). */
  target = computed(() => this.picking() ?? this.nextEmpty());
  targetLabel = computed(() => {
    const t = this.target();
    if (!t) return "";
    return this.t().option(this.t().kinds[t.kind], t.slot + 1);
  });
  private byId = computed(() => new Map(this.champs().map((c) => [c.id, c])));
  /** Primero los que empiezan con lo escrito ("vi" → Vi antes que Anivia), para que Enter acierte. */
  filtered = computed(() => {
    const q = norm(this.query());
    const hits = this.champs().filter((c) => norm(c.name).includes(q));
    const starts = (c: Champ) => norm(c.name).startsWith(q);
    return [...hits.filter(starts), ...hits.filter((c) => !starts(c))];
  });
  private search = viewChild<ElementRef<HTMLInputElement>>("search");
  private unlisten?: UnlistenFn;

  constructor() {
    effect(() => this.search()?.nativeElement.focus());
    effect(() => (document.documentElement.lang = this.config()?.lang ?? "es"));
    effect(() => {
      const locale = this.ddragon();
      if (locale) this.loadChamps(locale);
    });
    // El texto lo arma Rust, igual que el que se envía en la partida.
    effect(() => {
      const cfg = this.config();
      if (!cfg?.chat) return;
      const names = Object.fromEntries(this.champs().map((c) => [c.id, c.name]));
      const preview = { ...cfg, chat_greeting: this.greeting() };
      invoke<string>("chat_preview", { cfg: preview, position: this.chatRole(), names }).then((t) => this.chatPreview.set(t));
    });
  }

  async ngOnInit() {
    const [cfg, st, detected] = await Promise.all([
      invoke<Config>("get_config"),
      invoke<Status>("get_status"),
      invoke<string>("detected_league_dir"),
    ]);
    const fixed = this.withGreeting(cfg);
    this.config.set(fixed);
    if (fixed.chat_greeting !== cfg.chat_greeting) this.save(fixed);
    this.status.set(st);
    this.dir.set(cfg.league_dir);
    this.greeting.set(fixed.chat_greeting);
    this.dirDetected.set(detected);
    this.unlisten = await listen<Status>("status", (e) => this.status.set(e.payload));
    getVersion().then((v) => this.version.set(v));
    this.checkUpdate(false);
  }

  /** Al abrir la ventana se busca en silencio; un fallo solo se muestra si lo pidió el usuario. */
  async checkUpdate(manual: boolean) {
    this.update.set({ state: "checking" });
    try {
      this.pending = (await check()) ?? undefined;
      this.update.set(this.pending ? { state: "available", version: this.pending.version } : { state: "latest" });
    } catch {
      this.update.set({ state: manual ? "error" : "idle" });
    }
  }

  /** Descarga e instala; en Windows el instalador cierra la app para reemplazarla. */
  async installUpdate() {
    const u = this.pending;
    if (!u) return;
    let total = 0;
    let done = 0;
    this.update.set({ state: "downloading", version: u.version });
    try {
      await u.downloadAndInstall((e) => {
        if (e.event === "Started") total = e.data.contentLength ?? 0;
        if (e.event === "Progress" && total) {
          done += e.data.chunkLength;
          this.update.set({ state: "downloading", version: u.version, progress: Math.round((done * 100) / total) });
        }
      });
    } catch {
      this.update.set({ state: "error" });
    }
  }

  ngOnDestroy() {
    this.unlisten?.();
  }

  private async loadChamps(locale: string) {
    try {
      const [version] = await (await fetch(`${DDRAGON}/api/versions.json`)).json();
      const { data } = await (await fetch(`${DDRAGON}/cdn/${version}/data/${locale}/champion.json`)).json();
      // Si se cambió de idioma mientras descargaba, manda la descarga más nueva.
      if (locale !== this.ddragon()) return;
      const list: Champ[] = Object.values<any>(data).map((c) => ({
        id: Number(c.key),
        name: c.name,
        icon: `${DDRAGON}/cdn/${version}/img/champion/${c.image.full}`,
      }));
      this.champs.set(list.sort((a, b) => a.name.localeCompare(b.name, locale.slice(0, 2))));
      this.champsError.set(false);
    } catch {
      this.champsError.set(true);
    }
  }

  champ(id: number | undefined) {
    return id === undefined ? undefined : this.byId().get(id);
  }

  list(kind: Kind): number[] {
    return this.config()?.roles[this.role()]?.[kind] ?? [];
  }

  private nextEmpty(): { kind: Kind; slot: number } | null {
    const kind = this.kinds.find((k) => this.list(k).length < 3);
    return kind ? { kind, slot: this.list(kind).length } : null;
  }

  isPicking(kind: Kind, slot: number) {
    const t = this.target();
    return t?.kind === kind && t.slot === slot;
  }

  open(kind: Kind, slot: number) {
    this.query.set("");
    this.picking.set({ kind, slot });
    this.search()?.nativeElement.focus();
  }

  cancel() {
    this.query.set("");
    this.picking.set(null);
  }

  selectRole(key: string) {
    this.role.set(key);
    this.picking.set(null);
  }

  selectTab(tab: "champs" | "options") {
    this.tab.set(tab);
    this.picking.set(null);
  }

  toggle(key: Switch, on: boolean) {
    this.save({ ...this.config()!, [key]: on });
  }

  choose(c: Champ | undefined) {
    const t = this.target();
    if (!t || !c) return;
    const list = [...this.list(t.kind)];
    if (t.slot < list.length) list[t.slot] = c.id;
    else list.push(c.id);
    this.setList(t.kind, list.filter((id, i) => list.indexOf(id) === i));
    this.cancel();
  }

  remove(kind: Kind, slot: number) {
    this.setList(kind, this.list(kind).filter((_, i) => i !== slot));
    this.picking.set(null);
  }

  dragStart(e: DragEvent, kind: Kind, slot: number) {
    this.dragging.set({ kind, slot });
    e.dataTransfer!.effectAllowed = "move";
    e.dataTransfer!.setData("text/plain", kind + slot);
  }

  dragOver(e: DragEvent, kind: Kind, slot: number) {
    // Solo dentro de la misma lista: un pick no pasa a bans, y lo que venga de afuera no hace nada.
    if (this.dragging()?.kind !== kind) return;
    e.preventDefault();
    e.dataTransfer!.dropEffect = "move";
    this.over.set(kind + slot);
  }

  drop(kind: Kind, slot: number) {
    const d = this.dragging();
    if (d?.kind === kind) this.move(kind, d.slot, slot);
    this.dragEnd();
  }

  dragEnd() {
    this.dragging.set(null);
    this.over.set(null);
  }

  /** Flechas del teclado: un lugar a la izquierda o a la derecha, y el foco lo sigue. */
  step(kind: Kind, slot: number, by: number) {
    if (this.move(kind, slot, slot + by)) setTimeout(() => document.querySelector<HTMLElement>(`[data-slot="${kind}${slot + by}"]`)?.focus());
  }

  private move(kind: Kind, from: number, to: number) {
    const list = moved(this.list(kind), from, to);
    const changed = list !== this.list(kind);
    if (changed) {
      this.setList(kind, list);
      this.picking.set(null);
    }
    return changed;
  }

  private setList(kind: Kind, list: number[]) {
    const cfg = this.config()!;
    const current = cfg.roles[this.role()] ?? { bans: [], picks: [] };
    this.save({ ...cfg, roles: { ...cfg.roles, [this.role()]: { ...current, [kind]: list.slice(0, 3) } } });
  }

  saveGreeting() {
    this.save({ ...this.config()!, chat_greeting: this.greeting() });
  }

  setLang(lang: string) {
    const cfg = this.withGreeting({ ...this.config()!, lang });
    this.greeting.set(cfg.chat_greeting);
    this.save(cfg);
  }

  /** Rust cambia el tamaño de la ventana al guardar. */
  setSize(window_size: string) {
    this.save({ ...this.config()!, window_size });
  }

  /** El saludo de fábrica sigue al idioma; uno escrito a mano no se toca. */
  private withGreeting(cfg: Config): Config {
    const factory = LANGS.some((l) => TEXTS[l.key].greetingDefault === cfg.chat_greeting);
    return factory ? { ...cfg, chat_greeting: (TEXTS[cfg.lang] ?? TEXTS["es"]).greetingDefault } : cfg;
  }

  /** Cambiar la carpeta reinicia la app para vigilar la nueva. */
  applyDir() {
    this.save({ ...this.config()!, league_dir: this.dir().trim() });
  }

  tryCoach() {
    openUrl(LCOACH_URL);
  }

  donate() {
    openUrl(this.donateUrl);
  }

  private save(cfg: Config) {
    this.config.set(cfg);
    invoke("set_config", { cfg });
  }
}
