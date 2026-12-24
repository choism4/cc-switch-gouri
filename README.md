# CC Switch on Gouri v0.4.0 (`CGO_ENABLED=0`)

This local showcase migrates [`farion1231/cc-switch`](https://github.com/farion1231/cc-switch) (`v4.0.50`, MIT License — copyright Jason Young / CC Switch contributors; upstream [`LICENSE`](./LICENSE) preserved intact) onto **Gouri `v0.4.0`** (`CGO_ENABLED=0`) with **one file changed in `src/`** (while [`vite.config.ts`](./vite.config.ts) adds opt-in `GOURI=1` module aliases).

![CC Switch running live on macOS WKWebView via Gouri v0.4.0](./cc-switch-gouri-live.png)

## Architecture

- **Frontend (`src/`):** Unmodified, except that `AboutSection.tsx` hides the update button: this port does not update itself. Opt-in `GOURI=1` aliases in [`vite.config.ts`](./vite.config.ts) route `@tauri-apps/*` imports to `.gouri/tauri-compat/`.
- **Upstream Rust Domain (`src-tauri/`):** Functional parity except `GEMINI_OAUTH_CLIENT_ID` / `GEMINI_OAUTH_CLIENT_SECRET` in [`src-tauri/src/services/subscription.rs`](./src-tauri/src/services/subscription.rs) read from `option_env!` / `std::env::var` instead of upstream hardcoded Google OAuth literals (GitHub Secret Scanning Push Protection compliance on standalone mirror).
- **Desktop Shell (`gouri-backend/`):** Cross-platform Pure Go (`CGO_ENABLED=0`, compiling cleanly on `darwin`, `linux`, and `windows`) built on Gouri `v0.4.0` (`Go stdlib + ebitengine/purego`), providing native WebView, Overlay titlebar & traffic lights (`trafficLightPosition`), per-window `IPCPolicy` capabilities (`capabilities/default.json` + `capabilities/tray-panel.json`), strict SHA-256 CSP response headers, active single-instance locking & `ccswitch://` deep-link forwarding, close-to-tray (`minimize_to_tray_on_close`), native tray menu + quick `tray-panel` popover, Minisign Ed25519 auto-updater (`rid` resource lifecycle), scoped opener/dialog directories, `process`, `log`, `autostart`, and `window-state`.
- **Domain Services (`gouri-domain-bridge/` -> `libcc_switch_domain.*`):** Official Gouri **Rung 2** C-ABI `cdylib` loaded from Pure Go via `purego`. Compiles upstream `src-tauri/src/` domain services, startup migrations/recovery passes, background schedulers, localized tray builder (`tray.rs`), lightweight mode (`lightweight.rs`), and commands with **zero `tauri`, `wry`, `tao`, `webkit`, or `objc2-web-kit` dependencies**.

## Headline Numbers (Apple M4 Pro, 12-core unthrottled)

| Metric | Rust Tauri v2 (`src-tauri/`) | Gouri Go Shell (`gouri-backend/`) |
| --- | --- | --- |
| Clean debug build | `96.530 s` | `3.735 s` (**25.8× faster**) |
| 1-line incremental rebuild (median of 3) | `20.587 s` | `0.445 s` (**46.3× faster**) |
| Clean release build | `175.966 s` | `3.547 s` (**49.6× faster**) |
| 20-worktree build cache | `95.1 GiB` (`20 × 4.76 GiB`) | `137.5 MiB` (shared `GOCACHE`) |
| Parity | `373 / 373` commands | `0` stubs, `1` file changed in `src/` |

See [`BENCHMARK.md`](./BENCHMARK.md) for full methodology, including cold build numbers for the one-time Zero-Tauri Rust domain `cdylib` (`81.0 s` release, `27 MB`).

## Running Locally (Isolated Clean `HOME`)

```bash
# 1. Install frontend dependencies & build renderer with opt-in GOURI=1 aliases
pnpm install --frozen-lockfile
GOURI=1 pnpm run build:renderer
rm -rf gouri-backend/dist && cp -R dist gouri-backend/dist

# 2. Rebuild Zero-Tauri domain cdylib
cargo build --release --manifest-path gouri-domain-bridge/Cargo.toml
cp gouri-domain-bridge/target/release/libcc_switch_domain.dylib gouri-backend/frameworks/

# 3. Run Zero-Cgo Go verification tests & cross-OS builds (isolated temp HOME)
(cd gouri-backend && CGO_ENABLED=0 go test -count=1 ./...)
(cd gouri-backend && GOOS=linux GOARCH=amd64 CGO_ENABLED=0 go build ./...)
(cd gouri-backend && GOOS=windows GOARCH=amd64 CGO_ENABLED=0 go build ./...)

# 4. Package signed macOS .app bundle
gouri build --dir ./gouri-backend --out /tmp/cc-switch-gouri-bundle --json

# 5. Launch with an isolated HOME so personal configs/keys are never read
HOME=/tmp/cc-switch-clean-home "/tmp/cc-switch-gouri-bundle/CC Switch.app/Contents/MacOS/CC-Switch"
```

## License & Attribution

Upstream `cc-switch` is MIT-licensed by its original authors (`farion1231/cc-switch`). See [`LICENSE`](./LICENSE).
