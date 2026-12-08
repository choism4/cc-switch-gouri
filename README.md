# CC Switch on Gouri v0.3.0 (`CGO_ENABLED=0`)

This local showcase migrates [`farion1231/cc-switch`](https://github.com/farion1231/cc-switch) (`v4.0.50`, MIT License — copyright Jason Young / CC Switch contributors; upstream [`LICENSE`](./LICENSE) preserved intact) onto **Gouri `v0.3.0`** (`CGO_ENABLED=0`) with **0 lines changed in `src/`** and **0 stubs across all 373 commands**.

![CC Switch running live on macOS WKWebView via Gouri v0.3.0](./cc-switch-gouri-live.png)

## Architecture

- **Frontend (`src/`):** Unmodified (**0 lines changed**). Opt-in `GOURI=1` aliases in [`vite.config.ts`](./vite.config.ts) route `@tauri-apps/*` imports to `.gouri/tauri-compat/`.
- **Desktop Shell (`gouri-backend/`):** 100% Pure Go (`CGO_ENABLED=0`) built on Gouri `v0.3.0` (`Go stdlib + ebitengine/purego`), providing native macOS `WKWebView`, Overlay titlebar & traffic lights, `window`, `webview.setZoom`, `tray`, `menu`, `autostart`, `deep-link` (`ccswitch://`), `updater` (Minisign Ed25519 + atomic `.app` swap), `dialog`, `fs`, `shell`/opener, `process`, `log`, `single-instance`, and `window-state`.
- **Domain Services (`gouri-domain-bridge/` -> `libcc_switch_domain.dylib`):** Official Gouri **Rung 2** C-ABI `cdylib` loaded from Pure Go via `purego.Dlopen`. Reuses `cc-switch`'s existing 433k-line Rust domain core (SQLite, proxy/failover, MCP, skills, prompts, sessions, OAuth, provider parsers) and all **373** commands with **zero `tauri`, `wry`, `tao`, `webkit`, `muda`, `tray-icon`, or `rfd` dependencies**.

## Headline Numbers (Apple M4 Pro, 12-core unthrottled)

| Metric | Rust Tauri v2 (`src-tauri/`) | Gouri v0.3.0 Go Shell (`gouri-backend/`) |
| --- | --- | --- |
| Clean debug build | `96.530 s` | `3.735 s` (**25.8× faster**) |
| 1-line incremental rebuild (median of 3) | `20.587 s` | `0.445 s` (**46.3× faster**) |
| Clean release build | `175.966 s` | `3.547 s` (**49.6× faster**) |
| 20-worktree build cache | `95.1 GiB` (`20 × 4.76 GiB`) | `137.5 MiB` (shared `GOCACHE`) |
| Command parity | `373 / 373` | `373 / 373` (`0` stubs, `0` lines changed in `src/`) |

See [`BENCHMARK.md`](./BENCHMARK.md) for full methodology, including cold build numbers for the one-time Zero-Tauri Rust domain `cdylib` (`81.0 s` release, `27 MB`).

## Running Locally (Isolated Clean `HOME`)

```bash
# 1. Build frontend with opt-in GOURI=1 aliases
GOURI=1 pnpm run build:renderer

# 2. (Optional) Rebuild Zero-Tauri domain cdylib
cargo build --release --manifest-path gouri-domain-bridge/Cargo.toml
cp gouri-domain-bridge/target/release/libcc_switch_domain.dylib gouri-backend/frameworks/

# 3. Run Zero-Cgo Go verification tests (isolated temp HOME)
(cd gouri-backend && CGO_ENABLED=0 go test -v ./...)

# 4. Package signed macOS .app bundle
gouri build --dir ./gouri-backend --out /tmp/cc-switch-gouri-bundle --json

# 5. Launch with an isolated HOME so personal configs/keys are never read
HOME=/tmp/cc-switch-clean-home "/tmp/cc-switch-gouri-bundle/CC Switch.app/Contents/MacOS/CC-Switch"
```

## License & Attribution

Upstream `cc-switch` is MIT-licensed by its original authors (`farion1231/cc-switch`). See [`LICENSE`](./LICENSE).
