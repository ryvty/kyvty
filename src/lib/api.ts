import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type Loader = "vanilla" | "fabric" | "quilt" | "forge" | "neoforge";
export const LOADERS: Loader[] = ["vanilla", "fabric", "quilt", "forge", "neoforge"];
export const LOADER_NAMES: Record<Loader, string> = {
  vanilla: "Vanilla",
  fabric: "Fabric",
  quilt: "Quilt",
  forge: "Forge",
  neoforge: "NeoForge",
};

export interface Instance {
  id: string;
  name: string;
  mcVersion: string;
  loader: Loader;
  loaderVersion: string | null;
  versionId: string;
  created: number;
  lastPlayed: number | null;
  playtimeSecs: number;
  memoryMb: number | null;
  jvmArgs: string | null;
  javaPath: string | null;
  width: number | null;
  height: number | null;
  pinned: boolean;
  modCount: number;
  running: boolean;
  busy: boolean;
}

export interface Settings {
  memoryMb: number;
  optimizedFlags: boolean;
  jvmArgs: string;
  javaPath: string | null;
  concurrency: number;
  language: string;
  hideOnLaunch: boolean;
  showSnapshots: boolean;
  lastInstance: string | null;
}

export interface AppInfo {
  version: string;
  dataDir: string;
  os: string;
}

export interface Progress {
  instanceId: string;
  stage: string;
  doneFiles: number;
  totalFiles: number;
  doneBytes: number;
  totalBytes: number;
}

export interface Diagnosis {
  kind: string;
  detail: string | null;
}

export interface GameState {
  instanceId: string;
  state: "preparing" | "running" | "exited" | "crashed" | "error";
  code: number | null;
  message: string | null;
  diagnosis: Diagnosis[];
  playtimeSecs: number | null;
}

export interface LogLine {
  level: string;
  thread: string | null;
  time: number | null;
  message: string;
}

export interface Account {
  uuid: string;
  name: string;
  clientToken: string;
  added: number;
}

export interface AccountList {
  selected: string | null;
  accounts: Account[];
}

export interface VersionRow {
  id: string;
  kind: string;
  releaseTime: string;
  installed: boolean;
}

export interface LoaderVersion {
  version: string;
  stable: boolean;
}

export interface ModInfo {
  file: string;
  enabled: boolean;
  size: number;
  id: string | null;
  name: string;
  version: string | null;
  description: string | null;
  authors: string[];
  loader: string | null;
  icon: string | null;
  projectId: string | null;
}

export interface SkinInfo {
  name: string;
  skin: string | null;
  cape: string | null;
  slim: boolean;
  skinUrl: string | null;
}

export type ProjectType = "mod" | "modpack" | "resourcepack" | "shader";

export interface SearchQuery {
  query: string;
  projectType: ProjectType;
  loader?: string | null;
  gameVersion?: string | null;
  categories?: string[];
  sort?: string;
  offset?: number;
  limit?: number;
}

export interface SearchHit {
  project_id: string;
  slug: string;
  title: string;
  description: string;
  icon_url: string | null;
  downloads: number;
  follows: number;
  author: string;
  categories: string[];
  display_categories: string[];
  versions: string[];
  date_modified: string;
  project_type: string;
}

export interface SearchResult {
  hits: SearchHit[];
  total_hits: number;
  offset: number;
  limit: number;
}

export interface Project {
  id: string;
  slug: string;
  title: string;
  description: string;
  body: string;
  icon_url: string | null;
  downloads: number;
  followers: number;
  categories: string[];
  loaders: string[];
  game_versions: string[];
  gallery: { url: string; title: string | null; featured: boolean }[];
  source_url: string | null;
  issues_url: string | null;
  wiki_url: string | null;
  discord_url: string | null;
  project_type: string;
  updated: string | null;
}

export interface MrVersion {
  id: string;
  project_id: string;
  name: string;
  version_number: string;
  version_type: string;
  game_versions: string[];
  loaders: string[];
  date_published: string;
  downloads: number;
  files: { url: string; filename: string; primary: boolean; size: number; hashes: Record<string, string> }[];
  dependencies: { project_id: string | null; version_id: string | null; dependency_type: string }[];
}

export interface Installed {
  file: string;
  projectId: string;
  version: string;
}

export interface Update {
  file: string;
  projectId: string;
  current: string | null;
  latest: MrVersion;
}

export interface SystemJava {
  path: string;
  version: string;
  major: number;
}

export interface ApiError {
  code: string;
  message: string;
}

export function errText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e && typeof e === "object" && "message" in e) return String((e as ApiError).message);
  return String(e);
}

export function errCode(e: unknown): string | null {
  return e && typeof e === "object" && "code" in e ? String((e as ApiError).code) : null;
}

export interface InstancePatch {
  name?: string;
  memoryMb?: number | null;
  jvmArgs?: string | null;
  javaPath?: string | null;
  width?: number | null;
  height?: number | null;
  pinned?: boolean;
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  settingsGet: () => invoke<Settings>("settings_get"),
  settingsSet: (settings: Settings) => invoke<void>("settings_set", { settings }),
  versions: () => invoke<VersionRow[]>("versions_list"),
  loaderVersions: (loader: Loader, mc: string) => invoke<LoaderVersion[]>("loader_versions", { loader, mc }),
  instances: () => invoke<Instance[]>("instances_list"),
  createInstance: (spec: { name: string; mcVersion: string; loader: Loader; loaderVersion: string | null }) =>
    invoke<Instance>("instance_create", { spec }),
  updateInstance: (id: string, patch: InstancePatch) => invoke<Instance>("instance_update", { id, patch }),
  deleteInstance: (id: string) => invoke<void>("instance_delete", { id }),
  launch: (id: string, server?: string | null) => invoke<void>("instance_launch", { id, server: server ?? null }),
  kill: (id: string) => invoke<boolean>("instance_kill", { id }),
  logs: (id: string) => invoke<LogLine[]>("instance_logs", { id }),
  openFolder: (id: string | null, kind = "") => invoke<void>("open_folder", { id, kind }),
  openUrl: (url: string) => invoke<void>("open_url", { url }),
  accounts: () => invoke<AccountList>("accounts_list"),
  login: (login: string, password: string, totp: string | null) =>
    invoke<Account>("account_login", { login, password, totp }),
  selectAccount: (uuid: string) => invoke<void>("account_select", { uuid }),
  removeAccount: (uuid: string) => invoke<void>("account_remove", { uuid }),
  skin: (name: string) => invoke<SkinInfo>("skin_lookup", { name }),
  mods: (id: string, kind: string) => invoke<ModInfo[]>("mods_list", { id, kind }),
  modToggle: (id: string, kind: string, file: string, enabled: boolean) =>
    invoke<string>("mod_toggle", { id, kind, file, enabled }),
  modRemove: (id: string, kind: string, file: string) => invoke<void>("mod_remove", { id, kind, file }),
  search: (query: SearchQuery) => invoke<SearchResult>("modrinth_search", { query }),
  project: (id: string) => invoke<Project>("modrinth_project", { id }),
  projectVersions: (id: string, loader: string | null, mc: string | null) =>
    invoke<MrVersion[]>("modrinth_versions", { id, loader, mc }),
  install: (instanceId: string, projectId: string, versionId: string | null = null) =>
    invoke<Installed[]>("modrinth_install", { instanceId, projectId, versionId }),
  installModpack: (projectId: string, versionId: string | null = null) =>
    invoke<Instance>("modpack_install", { projectId, versionId }),
  importMrpack: (path: string) => invoke<Instance>("mrpack_import", { path }),
  pickMrpack: () => invoke<string | null>("pick_mrpack"),
  pickJava: () => invoke<string | null>("pick_java"),
  checkUpdates: (id: string) => invoke<Update[]>("mods_check_updates", { id }),
  applyUpdate: (id: string, file: string, latest: MrVersion) =>
    invoke<string>("mods_apply_update", { id, file, latest }),
  detectJava: () => invoke<SystemJava[]>("java_detect"),
  windowReady: () => invoke<void>("window_ready"),
};

export function on<T>(event: string, cb: (payload: T) => void): Promise<UnlistenFn> {
  return listen<T>(event, (e) => cb(e.payload));
}
