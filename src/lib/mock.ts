// Fake backend for running the UI in a plain browser (design work, screenshots).
// Never loaded inside the desktop app.
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import type { Instance, LogLine, ModInfo, SearchHit, Settings, VersionRow } from "./api";

const params = new URLSearchParams(location.search);
const now = Math.floor(Date.now() / 1000);

function paintSkin(shirt: string, pants: string, hair: string, skinTone = "#c8987a"): string {
  const c = document.createElement("canvas");
  c.width = 64;
  c.height = 64;
  const g = c.getContext("2d")!;
  const box = (x: number, y: number, w: number, h: number, col: string) => {
    g.fillStyle = col;
    g.fillRect(x, y, w, h);
  };
  // head
  box(0, 8, 32, 8, skinTone);
  box(8, 0, 16, 8, hair);
  box(0, 8, 32, 3, hair);
  box(8, 8, 8, 2, hair);
  box(9, 12, 2, 1, "#ffffff");
  box(10, 12, 1, 1, "#2b3d8f");
  box(13, 12, 2, 1, "#ffffff");
  box(13, 12, 1, 1, "#2b3d8f");
  box(11, 14, 2, 1, "#8a5a44");
  // body + arms
  box(16, 16, 24, 4, shirt);
  box(16, 20, 24, 12, shirt);
  box(40, 16, 16, 4, shirt);
  box(40, 20, 16, 5, shirt);
  box(40, 25, 16, 7, skinTone);
  box(32, 48, 16, 16, shirt);
  box(32, 57, 16, 7, skinTone);
  // legs
  box(0, 16, 16, 16, pants);
  box(16, 48, 16, 16, pants);
  box(0, 29, 16, 3, "#3a3a3a");
  box(16, 61, 16, 3, "#3a3a3a");
  return c.toDataURL();
}

const skins: Record<string, { skin: string; slim: boolean }> = {
  steve: { skin: paintSkin("#2f8f83", "#3346a0", "#3b2a1a"), slim: false },
  alex: { skin: paintSkin("#5c8f2f", "#6b4a2b", "#d9772b", "#e6b894"), slim: true },
  notch: { skin: paintSkin("#6fa7c9", "#4a4ad0", "#2a1a10"), slim: false },
};

const instances: Instance[] = [
  mk("survival-pack", "Survival Pack", "1.21.4", "fabric", "0.16.9", 148, 3600 * 42 + 1260, now - 7200, true),
  mk("create-above", "Create: Above & Beyond", "1.20.1", "forge", "47.3.0", 212, 3600 * 17, now - 86400 * 3),
  mk("vanilla-latest", "1.21.4", "1.21.4", "vanilla", null, 0, 3600 * 3 + 900, now - 86400 * 9),
  mk("pvp-189", "PvP 1.8.9", "1.8.9", "vanilla", null, 0, 3600 * 88, now - 86400 * 40),
  mk("neo-tech", "Neo Tech", "1.21.1", "neoforge", "21.1.77", 96, 1800, null),
];

function mk(
  id: string,
  name: string,
  mc: string,
  loader: Instance["loader"],
  lv: string | null,
  mods: number,
  play: number,
  last: number | null,
  pinned = false,
): Instance {
  return {
    id,
    name,
    mcVersion: mc,
    loader,
    loaderVersion: lv,
    versionId: "",
    created: now - 86400 * 60,
    lastPlayed: last,
    playtimeSecs: play,
    memoryMb: null,
    jvmArgs: null,
    javaPath: null,
    width: null,
    height: null,
    pinned,
    modCount: mods,
    running: false,
    busy: false,
  };
}

const releases = [
  "1.21.4", "1.21.3", "1.21.2", "1.21.1", "1.21", "1.20.6", "1.20.4", "1.20.2", "1.20.1", "1.19.4",
  "1.19.2", "1.18.2", "1.17.1", "1.16.5", "1.15.2", "1.14.4", "1.12.2", "1.10.2", "1.8.9", "1.7.10",
];
const versions: VersionRow[] = [
  { id: "25w02a", kind: "snapshot", releaseTime: "2025-01-08T12:00:00+00:00", installed: false },
  { id: "24w46a", kind: "snapshot", releaseTime: "2024-11-13T12:00:00+00:00", installed: false },
  ...releases.map((id, i) => ({
    id,
    kind: "release",
    releaseTime: new Date(Date.UTC(2024, 11, 3) - i * 86400000 * 70).toISOString(),
    installed: ["1.21.4", "1.20.1", "1.8.9"].includes(id),
  })),
  { id: "b1.7.3", kind: "old_beta", releaseTime: "2011-07-08T00:00:00+00:00", installed: false },
  { id: "a1.2.6", kind: "old_alpha", releaseTime: "2010-12-03T00:00:00+00:00", installed: false },
];

const mods: ModInfo[] = [
  ["Sodium", "sodium", "0.6.5+mc1.21.4", "JellySquid, IMS", 1_020_000, "AANwtcpA"],
  ["Iris Shaders", "iris", "1.8.1+mc1.21.4", "coderbot, IMS", 2_400_000, "YL57xq9U"],
  ["Fabric API", "fabric-api", "0.114.0+1.21.4", "FabricMC", 2_100_000, "P7dR8mSH"],
  ["Lithium", "lithium", "0.14.3+mc1.21.4", "JellySquid", 690_000, "gvQqBUqZ"],
  ["Mod Menu", "modmenu", "13.0.0", "Prospector", 420_000, "mOgUt4GM"],
  ["Xaero's Minimap", "xaerominimap", "24.7.1", "xaero96", 1_300_000, null],
  ["Entity Culling", "entityculling", "1.7.3", "tr7zw", 210_000, null],
  ["Zoomify", "zoomify", "2.14.2", "isXander", 380_000, null],
].map(([name, id, version, authors, size, pid], i) => ({
  file: `${id}-${version}.jar${i === 6 ? ".disabled" : ""}`,
  enabled: i !== 6,
  size: size as number,
  id: id as string,
  name: name as string,
  version: version as string,
  description: null,
  authors: (authors as string).split(", "),
  loader: "fabric",
  icon: null,
  projectId: pid as string | null,
}));

const hits: SearchHit[] = [
  ["Sodium", "jellysquid3", "The fastest and most compatible rendering optimization mod for Minecraft.", 62_400_000, 21_300, ["optimization"]],
  ["Fabric API", "modmuss50", "Lightweight and modular API providing common hooks and intercompatibility measures.", 98_100_000, 19_800, ["library"]],
  ["Iris Shaders", "coderbot", "A modern shader pack loader for Minecraft intended to be compatible with existing OptiFine shader packs.", 51_900_000, 16_200, ["decoration", "optimization"]],
  ["Create", "simibubi", "Aesthetic technology that empowers the player with a variety of tools and blocks.", 18_500_000, 12_100, ["technology", "decoration"]],
  ["Lithium", "jellysquid3", "No-compromises game logic optimization mod. Improves tick times without changing behaviour.", 34_600_000, 9_700, ["optimization"]],
  ["Xaero's Minimap", "thexaero", "Displays the nearby world terrain, players, mobs, entities in the corner of your screen.", 22_300_000, 7_500, ["adventure", "utility"]],
  ["Distant Horizons", "James Seibel", "See farther without turning your game into a slideshow. A level of detail mod.", 9_800_000, 8_900, ["optimization", "worldgen"]],
  ["Farmer's Delight", "vectorwing", "A gentle expansion to cooking and farming, no seed dealer required.", 12_700_000, 6_200, ["food", "decoration"]],
].map(([title, author, description, downloads, follows, cats], i) => ({
  project_id: `p${i}`,
  slug: String(title).toLowerCase().replace(/[^a-z]+/g, "-"),
  title: title as string,
  description: description as string,
  icon_url: null,
  downloads: downloads as number,
  follows: follows as number,
  author: author as string,
  categories: cats as string[],
  display_categories: cats as string[],
  versions: ["1.21.4"],
  date_modified: "2025-01-01",
  project_type: "mod",
}));

let settings: Settings = {
  memoryMb: 6144,
  optimizedFlags: true,
  jvmArgs: "",
  javaPath: null,
  concurrency: 48,
  language: params.get("lang") ?? "",
  hideOnLaunch: false,
  showSnapshots: false,
  lastInstance: "survival-pack",
};

const accounts = params.get("state") === "fresh"
  ? { selected: null, accounts: [] as { uuid: string; name: string; clientToken: string; added: number }[] }
  : {
      selected: "a1",
      accounts: [
        { uuid: "a1", name: "Steve", clientToken: "x", added: now },
        { uuid: "a2", name: "Alex", clientToken: "y", added: now },
      ],
    };

const logs: LogLine[] = [
  ["INFO", "main", "Loading Minecraft 1.21.4 with Fabric Loader 0.16.9"],
  ["INFO", "main", "Loading 148 mods:"],
  ["INFO", "main", "authlib-injector: Authentication server: https://authserver.ely.by/api/authlib-injector"],
  ["WARN", "main", "Mod 'Zoomify' (zoomify) 2.14.2 recommends version 3.x of mod 'yet_another_config_lib'"],
  ["INFO", "Render thread", "Setting user: Steve"],
  ["INFO", "Render thread", "Backend library: LWJGL version 3.3.3-snapshot"],
  ["INFO", "Render thread", "OpenGL: NVIDIA GeForce RTX 4070/PCIe/SSE2 GL version 4.6.0 NVIDIA 566.36"],
  ["INFO", "Render thread", "Reloading ResourceManager: vanilla, fabric, sodium, iris, lithium, modmenu"],
  ["WARN", "Worker-Main-3", "Missing sound for event: minecraft:item.goat_horn.sound.7"],
  ["INFO", "Render thread", "Loaded 1452 recipes"],
  ["ERROR", "Render thread", "Failed to load shader pack 'ComplementaryReimagined_r5.3': unsupported uniform 'frameTimeSmooth'"],
  ["INFO", "Render thread", "Connecting to mc.example.org, 25565"],
].map(([level, thread, message], i) => ({ level, thread, message, time: Date.now() - (12 - i) * 1300 }));

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function fakeLaunch(id: string) {
  const stages: [string, number, number][] = [
    ["libraries", 214, 64_000_000],
    ["assets", 3405, 610_000_000],
  ];
  await emit("game-state", { instanceId: id, state: "preparing", code: null, message: null, diagnosis: [], playtimeSecs: null });
  for (const [stage, files, bytes] of stages) {
    for (let i = 0; i <= 20; i++) {
      await emit("progress", {
        instanceId: id,
        stage,
        doneFiles: Math.round((files * i) / 20),
        totalFiles: files,
        doneBytes: Math.round((bytes * i) / 20),
        totalBytes: bytes,
      });
      await sleep(70);
    }
  }
  await emit("game-state", { instanceId: id, state: "running", code: null, message: null, diagnosis: [], playtimeSecs: null });
  for (const l of logs) {
    await emit("game-log", { instanceId: id, lines: [{ ...l, time: Date.now() }] });
    await sleep(120);
  }
}

export function installMock() {
  mockWindows("main");
  const empty = params.get("state") === "empty";
  mockIPC(
    async (cmd, args) => {
      const a = (args ?? {}) as Record<string, unknown>;
      switch (cmd) {
        case "app_info":
          return { version: "0.1.0", dataDir: "C:\\Users\\you\\AppData\\Roaming\\.doza", os: "windows" };
        case "settings_get":
          return settings;
        case "settings_set":
          settings = a.settings as Settings;
          return null;
        case "versions_list":
          await sleep(250);
          return versions;
        case "loader_versions":
          await sleep(200);
          return a.loader === "fabric"
            ? [{ version: "0.16.9", stable: true }, { version: "0.16.8", stable: true }, { version: "0.16.10-beta.1", stable: false }]
            : a.loader === "neoforge"
              ? [{ version: "21.1.77", stable: true }, { version: "21.1.76", stable: true }]
              : [{ version: `${a.mc}-47.3.0`, stable: true }];
        case "instances_list":
          return empty ? [] : instances;
        case "instance_create": {
          const s = a.spec as { name: string; mcVersion: string; loader: Instance["loader"]; loaderVersion: string | null };
          const inst = mk(`new-${instances.length}`, s.name || s.mcVersion, s.mcVersion, s.loader, s.loaderVersion, 0, 0, null);
          instances.unshift(inst);
          return inst;
        }
        case "instance_launch":
          void fakeLaunch(a.id as string);
          return null;
        case "instance_kill":
          await emit("game-state", { instanceId: a.id, state: "exited", code: 0, message: null, diagnosis: [], playtimeSecs: 60 });
          return true;
        case "instance_logs":
          return a.id === "survival-pack" ? logs : [];
        case "accounts_list":
          return accounts;
        case "account_login":
          await sleep(500);
          if (a.password === "2fa" && !a.totp) throw { code: "2fa", message: "two-factor code required" };
          return { uuid: "a3", name: String(a.login), clientToken: "z", added: now };
        case "skin_lookup": {
          await sleep(150);
          const k = String(a.name).toLowerCase();
          const s = skins[k];
          return { name: a.name, skin: s?.skin ?? null, cape: null, slim: s?.slim ?? false, skinUrl: s ? "https://ely.by/x.png" : null };
        }
        case "mods_list":
          await sleep(120);
          return a.kind === "mods" && a.id === "survival-pack" ? mods : [];
        case "modrinth_search":
          await sleep(200);
          return { hits, total_hits: 48213, offset: 0, limit: 24 };
        case "modrinth_project": {
          const h = hits.find((x) => x.project_id === a.id) ?? hits[0];
          return {
            ...h,
            id: h.project_id,
            body: `## About\n\n${h.description}\n\n- Works with **Fabric** and **Quilt**\n- Client and server\n\n\`\`\`\nno config needed\n\`\`\``,
            followers: h.follows,
            loaders: ["fabric", "quilt"],
            game_versions: ["1.21.4"],
            gallery: [],
            source_url: "https://github.com/example/mod",
            issues_url: "https://github.com/example/mod/issues",
            wiki_url: null,
            discord_url: null,
            updated: null,
          };
        }
        case "modrinth_versions":
          return ["0.6.5", "0.6.4", "0.6.3", "0.6.0-beta.2"].map((v, i) => ({
            id: `v${i}`,
            project_id: a.id,
            name: v,
            version_number: `${v}+mc1.21.4`,
            version_type: v.includes("beta") ? "beta" : "release",
            game_versions: ["1.21.3", "1.21.4"],
            loaders: ["fabric", "quilt"],
            date_published: "2025-01-01",
            downloads: 1000,
            files: [],
            dependencies: [],
          }));
        case "modrinth_install":
          await sleep(700);
          return [{ file: "x.jar", projectId: a.projectId, version: "1.0" }];
        case "mods_check_updates":
          await sleep(600);
          return [];
        case "java_detect":
          return [{ path: "C:\\Program Files\\Eclipse Adoptium\\jdk-21.0.5.11-hotspot\\bin\\java.exe", version: "21.0.5", major: 21 }];
        default:
          return null;
      }
    },
    { shouldMockEvents: true },
  );

  const screen = params.get("screen");
  const tab = params.get("tab");
  const run = params.get("run");
  if (screen || tab || run || params.get("palette") || params.get("login")) {
    void import("./store.svelte").then(({ app, launch }) => {
      const apply = () => {
        if (!app.ready) return setTimeout(apply, 30);
        if (screen) app.screen = screen as typeof app.screen;
        if (tab) app.instanceTab = tab as typeof app.instanceTab;
        if (params.get("select")) app.selected = params.get("select");
        if (run === "crash") {
          app.run[app.selected!] = {
            state: "crashed",
            startedAt: null,
            last: {
              instanceId: app.selected!,
              state: "crashed",
              code: 1,
              message: null,
              diagnosis: [{ kind: "mod_dependencies", detail: "- Mod 'Sodium Extra' (sodium-extra) 0.6.0 requires any version of sodium, which is missing!" }],
              playtimeSecs: 4,
            },
          };
          app.logs[app.selected!] = logs;
        } else if (run) {
          void launch(app.selected!);
        }
        if (params.get("state") === "fresh") app.accounts = { selected: null, accounts: [] };
        if (params.get("palette")) app.palette = true;
        if (params.get("login")) app.login = true;
      };
      apply();
    });
  }
}
