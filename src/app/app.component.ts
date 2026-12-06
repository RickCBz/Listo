import { Component, ElementRef, OnDestroy, OnInit, computed, effect, signal, viewChild } from "@angular/core";
import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import { check, Update } from "@tauri-apps/plugin-updater";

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
type Switch = "accept" | "ban" | "pick" | "runes" | "chat" | "autostart";

const DDRAGON = "https://ddragon.leagueoflegends.com";
/** Enlace de donación (Ko-fi). Vacío = el botón no se muestra. */
const DONATE_URL = "https://ko-fi.com/rickcb";

const norm = (s: string) =>
  s.normalize("NFD").replace(/[̀-ͯ]/g, "").replace(/[^a-z0-9]/gi, "").toLowerCase();

@Component({
  selector: "app-root",
  templateUrl: "./app.component.html",
})
export class AppComponent implements OnInit, OnDestroy {
  readonly roles = [
    { key: "top", label: "Top" },
    { key: "jungle", label: "Jungla" },
    { key: "middle", label: "Mid" },
    { key: "bottom", label: "ADC" },
    { key: "utility", label: "Support" },
    { key: "any", label: "Todos" },
  ];
  readonly kinds: { key: Kind; label: string }[] = [
    { key: "picks", label: "Elegir" },
    { key: "bans", label: "Banear" },
  ];
  readonly switches: { key: Switch; title: string; hint: string }[] = [
    { key: "accept", title: "Aceptar partida", hint: "En cuanto aparece." },
    { key: "ban", title: "Banear", hint: "Marca al empezar y confirma con 5 s restantes." },
    { key: "pick", title: "Elegir campeón", hint: "Bloquea con 5 s restantes si no lo hiciste tú." },
    { key: "runes", title: "Runas recomendadas", hint: "Solo en tu página de runas «Listo»." },
    { key: "chat", title: "Mensaje en el chat", hint: "Al empezar la selección, avisa tu rol, picks y bans." },
    { key: "autostart", title: "Iniciar con Windows", hint: "Espera a LoL sin gastar recursos." },
  ];
  readonly slots = [0, 1, 2];
  /** "" = a ciegas: sin rol ni bans. */
  readonly previewRoles = [...this.roles.filter((r) => r.key !== "any"), { key: "", label: "A ciegas" }];
  readonly donateUrl = DONATE_URL;
  readonly year = new Date().getFullYear();

  tab = signal<"champs" | "options">("champs");
  config = signal<Config | null>(null);
  status = signal<Status>({ text: "Conectando…", active: false, paused: false, notice: "" });
  champs = signal<Champ[]>([]);
  champsError = signal(false);
  role = signal("top");
  picking = signal<{ kind: Kind; slot: number } | null>(null);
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
    const kind = this.kinds.find((k) => k.key === t.kind)!.label;
    return `${kind} · opción ${t.slot + 1}`;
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
    this.config.set(cfg);
    this.status.set(st);
    this.dir.set(cfg.league_dir);
    this.greeting.set(cfg.chat_greeting);
    this.dirDetected.set(detected);
    this.unlisten = await listen<Status>("status", (e) => this.status.set(e.payload));
    this.loadChamps();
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

  private async loadChamps() {
    try {
      const [version] = await (await fetch(`${DDRAGON}/api/versions.json`)).json();
      const { data } = await (await fetch(`${DDRAGON}/cdn/${version}/data/es_MX/champion.json`)).json();
      const list: Champ[] = Object.values<any>(data).map((c) => ({
        id: Number(c.key),
        name: c.name,
        icon: `${DDRAGON}/cdn/${version}/img/champion/${c.image.full}`,
      }));
      this.champs.set(list.sort((a, b) => a.name.localeCompare(b.name, "es")));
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
    const kind = this.kinds.map((k) => k.key).find((k) => this.list(k).length < 3);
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

  private setList(kind: Kind, list: number[]) {
    const cfg = this.config()!;
    const current = cfg.roles[this.role()] ?? { bans: [], picks: [] };
    this.save({ ...cfg, roles: { ...cfg.roles, [this.role()]: { ...current, [kind]: list.slice(0, 3) } } });
  }

  saveGreeting() {
    this.save({ ...this.config()!, chat_greeting: this.greeting() });
  }

  /** Cambiar la carpeta reinicia la app para vigilar la nueva. */
  applyDir() {
    this.save({ ...this.config()!, league_dir: this.dir().trim() });
  }

  donate() {
    openUrl(this.donateUrl);
  }

  private save(cfg: Config) {
    this.config.set(cfg);
    invoke("set_config", { cfg });
  }
}
