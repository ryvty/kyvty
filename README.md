# Doza

Fast Minecraft launcher for Windows with **ely.by** accounts.

![Play](docs/play.png)

- **ely.by** sign-in (2FA included). Skins and multiplayer work in-game through authlib-injector.
- **Every version**: releases, snapshots, beta and alpha. Loaders: **Fabric, Quilt, Forge, NeoForge**.
- **Java handled for you**: the exact Mojang runtime each version needs downloads automatically.
- **Modrinth built in**: search mods, modpacks, resource packs and shaders; install with dependencies; check updates in one click.
- **`.mrpack` import**: double-click the file, drop it on the window, or install a modpack from the catalog.
- **3D skin viewer** for any ely.by nickname: walk, run, fly, cape and elytra.
- **Crash analysis**: a readable reason instead of a wall of stack trace.
- **Ctrl K** command palette: `1.21 fabric` creates an instance, `Notch` shows a skin, an instance name starts it.
- RU / EN.

## Why it's fast

- Rust core, Tauri shell, about 10 MB installed. No Electron.
- 48 parallel downloads over HTTP/2, SHA-1 verified, with retries.
- Files already checked are remembered, so the next launch skips rehashing.
- Libraries, assets and runtimes are shared by all instances.
- Tuned G1 flags by default.

| | |
|---|---|
| ![Launch](docs/launch.png) | ![Browse](docs/browse.png) |

## Develop

```sh
npm ci
npm run tauri dev      # app with hot reload
npm run dev            # UI only, fake backend, http://localhost:1420
cargo test -p doza-core
npm run check && npm test
```

Layout:

- `crates/doza-core`: all launcher logic (versions, downloads, Java, loaders, ely.by, Modrinth, mods, crash analysis). No UI.
- `src-tauri`: thin command/event layer.
- `src`: Svelte 5 UI.

CI builds the Windows installers (NSIS `.exe` and `.msi`) on every push. The `E2E` workflow downloads real Minecraft with each loader and checks that the game starts. Pushing a `v*` tag publishes a release.

Data lives in `%APPDATA%\.doza`; override it with `DOZA_HOME`.

## License

MIT
