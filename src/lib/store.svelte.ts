import {
  api,
  on,
  errText,
  type AccountList,
  type AppInfo,
  type GameState,
  type Instance,
  type LogLine,
  type Progress,
  type Settings,
  type SkinInfo,
} from "./api";
import { pickLanguage, translate, type Key } from "./i18n";

export type Screen = "play" | "new" | "browse" | "skins" | "settings";

export interface RunInfo {
  state: GameState["state"];
  startedAt: number | null;
  last: GameState | null;
}

export interface Toast {
  id: number;
  text: string;
  kind: "ok" | "error" | "info";
}

export const app = $state({
  ready: false,
  screen: "play" as Screen,
  info: null as AppInfo | null,
  settings: null as Settings | null,
  lang: "en" as "en" | "ru",
  instances: [] as Instance[],
  selected: null as string | null,
  accounts: { selected: null, accounts: [] } as AccountList,
  progress: {} as Record<string, Progress>,
  run: {} as Record<string, RunInfo>,
  logs: {} as Record<string, LogLine[]>,
  skins: {} as Record<string, SkinInfo | null>,
  toasts: [] as Toast[],
  palette: false,
  login: false,
  dragging: false,
  /** Instance picked in Browse; defaults to the selected one. */
  browseTarget: null as string | null,
  browsePreset: null as { query: string; type?: string } | null,
  skinQuery: null as string | null,
  instanceTab: "overview" as "overview" | "content" | "logs" | "settings",
});

export function t(key: Key, vars?: Record<string, string | number>): string {
  return translate(app.lang, key, vars);
}

let toastId = 0;
export function toast(text: string, kind: Toast["kind"] = "ok") {
  const id = ++toastId;
  app.toasts.push({ id, text, kind });
  setTimeout(() => {
    app.toasts = app.toasts.filter((x) => x.id !== id);
  }, kind === "error" ? 6000 : 3200);
}

export function fail(e: unknown) {
  toast(errText(e), "error");
}

export function selectedInstance(): Instance | null {
  return app.instances.find((i) => i.id === app.selected) ?? null;
}

export function activeAccount() {
  const a = app.accounts;
  return a.accounts.find((x) => x.uuid === a.selected) ?? a.accounts[0] ?? null;
}

export async function refreshInstances() {
  app.instances = await api.instances();
  if (!app.instances.some((i) => i.id === app.selected)) {
    const last = app.settings?.lastInstance;
    app.selected = app.instances.find((i) => i.id === last)?.id ?? app.instances[0]?.id ?? null;
  }
  for (const i of app.instances) {
    if (i.running && !app.run[i.id]) app.run[i.id] = { state: "running", startedAt: Date.now(), last: null };
  }
}

export async function refreshAccounts() {
  app.accounts = await api.accounts();
  const acc = activeAccount();
  if (acc) void loadSkin(acc.name);
}

export async function loadSkin(name: string, force = false): Promise<SkinInfo | null> {
  const key = name.toLowerCase();
  if (!force && key in app.skins) return app.skins[key];
  try {
    const s = await api.skin(name);
    app.skins[key] = s;
    return s;
  } catch {
    app.skins[key] = null;
    return null;
  }
}

export async function saveSettings(patch: Partial<Settings>) {
  if (!app.settings) return;
  const next = { ...app.settings, ...patch };
  app.settings = next;
  app.lang = pickLanguage(next.language, navigator.language);
  try {
    await api.settingsSet(next);
  } catch (e) {
    fail(e);
  }
}

export function go(screen: Screen) {
  app.screen = screen;
  app.palette = false;
}

export async function launch(id: string, server?: string) {
  if (!activeAccount()) {
    app.login = true;
    return;
  }
  app.run[id] = { state: "preparing", startedAt: null, last: null };
  app.logs[id] = [];
  try {
    await api.launch(id, server);
  } catch (e) {
    delete app.run[id];
    fail(e);
  }
}

export async function importPack(path: string) {
  try {
    toast(t("common.loading"), "info");
    const inst = await api.importMrpack(path);
    await refreshInstances();
    app.selected = inst.id;
    app.screen = "play";
    toast(t("toast.imported", { name: inst.name }));
  } catch (e) {
    fail(e);
  }
}

const MAX_LOG = 5000;

export async function init() {
  const [info, settings] = await Promise.all([api.appInfo(), api.settingsGet()]);
  app.info = info;
  app.settings = settings;
  app.lang = pickLanguage(settings.language, navigator.language);
  await Promise.all([refreshInstances(), refreshAccounts()]);

  await on<Progress>("progress", (p) => {
    app.progress[p.instanceId] = p;
  });
  await on<GameState>("game-state", (s) => {
    const prev = app.run[s.instanceId];
    app.run[s.instanceId] = {
      state: s.state,
      startedAt: s.state === "running" ? Date.now() : prev?.startedAt ?? null,
      last: s,
    };
    if (s.state !== "preparing") delete app.progress[s.instanceId];
    if (s.state === "error" && s.message) {
      toast(s.message, "error");
      if (/sign in|войдите|session expired/i.test(s.message)) app.login = true;
    }
    if (s.state !== "preparing" && s.state !== "running") void refreshInstances();
    else {
      const inst = app.instances.find((i) => i.id === s.instanceId);
      if (inst) inst.running = s.state === "running";
    }
  });
  await on<{ instanceId: string; lines: LogLine[] }>("game-log", ({ instanceId, lines }) => {
    const cur = app.logs[instanceId] ?? [];
    const next = cur.concat(lines);
    app.logs[instanceId] = next.length > MAX_LOG ? next.slice(next.length - MAX_LOG) : next;
  });
  await on("accounts-changed", () => void refreshAccounts());
  await on<string>("open-mrpack", (path) => void importPack(path));
  app.ready = true;
}
