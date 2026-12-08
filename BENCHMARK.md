# CC Switch — Rust Tauri v2 vs Gouri v0.3.0 (`CGO_ENABLED=0`) Benchmark

Reproducible, unthrottled side-by-side measurements of [`farion1231/cc-switch`](https://github.com/farion1231/cc-switch) (`v4.0.50`, MIT License) running on upstream Rust Tauri v2 (`src-tauri/`) vs Gouri `v0.3.0` (`gouri-backend/`, `CGO_ENABLED=0`).

## Hardware & Toolchain

| Item | Value |
| --- | --- |
| Machine | Apple M4 Pro (12-core CPU, 24 GB unified memory) |
| OS | macOS (darwin/arm64) |
| Go | `go1.26.0 darwin/arm64` (`CGO_ENABLED=0`) |
| Rust | `rustc 1.98.1` / `cargo 1.98.1` (unthrottled `CARGO_BUILD_JOBS=12`, `CARGO_INCREMENTAL=1`) |
| Node / Vite | Node `v25.9.0`, pnpm `9.12.0`, Vite `7.3.0` |
| Gouri Runtime Core | `v0.3.0` + `feat/cc-switch-core-gaps` (`Go stdlib + ebitengine/purego`) |

## Architecture (Honest Rung 2 Disclosure)

`farion1231/cc-switch` contains **433,508 lines of Rust** (`17 MB` across 490 `.rs` files) and **373 registered Tauri commands** (SQLite schema/migrations, local Axum/Hyper/Rustls proxy & failover engine, `rquickjs` usage scripts, `rmcp` MCP client, OAuth flows, session indexer, and 15+ AI CLI config parsers).

Following Gouri's **Ponytail Decision Ladder**, this migration uses **Rung 2 (Pure Go Gouri `v0.3.0` desktop shell + Zero-Tauri Rust domain `cdylib` loaded via `purego.Dlopen`)**:

- **Desktop shell (`gouri-backend/`, 100% Pure Go, `CGO_ENABLED=0`):** Native macOS `WKWebView`, Overlay titlebar & traffic lights, `window`, `webview.setZoom`, `tray`, `menu`, `autostart`, `deep-link` (`ccswitch://`), `updater` (Minisign Ed25519 + atomic `.app` swap), `dialog`, `fs`, `shell`/opener, `process`, `log`, `single-instance`, `window-state`, `clipboard`, `app`, `path`, and `os`.
- **Domain backend (`gouri-domain-bridge/` -> `libcc_switch_domain.dylib`):** Compiles upstream `src-tauri/src/` domain services and all **373** commands directly into a C-ABI `cdylib` with **zero `tauri`, zero `wry`, zero `tao`, zero `webkit`, zero `muda`, zero `tray-icon`, and zero `rfd`** dependencies (verified via `cargo tree`). Loaded from Go via `core.ResolveFramework` + `purego.Dlopen` with zero Cgo (`import "C"` absent).
- **Frontend (`src/`):** **0 lines changed** (`git diff --name-only -- src/` is empty). Opt-in `GOURI=1` Vite aliases route `@tauri-apps/*` to `.gouri/tauri-compat/`.
- **Command parity:** **373 / 373** domain commands + all native Gouri `v0.3.0` shell plugins (**0 stubs**).

## Build, Rebuild & Disk Cache Benchmarks (Apple M4 Pro, 12-core unthrottled)

### 1. Desktop Shell & Day-to-Day Iteration (Rust Tauri v2 vs Gouri v0.3.0 Pure Go Shell)

| Metric | Rust Tauri v2 (`src-tauri/`) | Gouri v0.3.0 Go Shell (`gouri-backend/`, `CGO_ENABLED=0`) | Delta |
| --- | --- | --- | --- |
| Clean debug build (empty cache) | `96.530 s` | `3.735 s` | **25.8× faster** |
| 1-line incremental rebuild (median of 3) | `20.587 s` (`32.874` / `20.587` / `18.615`) | `0.445 s` (`0.437` / `0.446` / `0.445`) | **46.3× faster** |
| Clean release build | `175.966 s` | `3.547 s` | **49.6× faster** |
| Signed `.app` bundle (`gouri build`, warm median of 3) | N/A (`cargo build` only above) | `0.528 s` (`3.708` cold / `0.528` / `0.445`) | sub-second packaging |
| Single worktree build cache | `4.76 GiB` (`4,987,196 KB` debug `target/`) | `137.5 MiB` (`140,824 KB` shared `GOCACHE`) | **35.4× smaller** |
| 20 parallel worktrees build cache | `95.1 GiB` (`20 × 4.76 GiB`) | `137.5 MiB` (1 shared `GOCACHE` across all worktrees) | **708× smaller** |
| Executable size (release, stripped) | `49 MB` (`cc-switch`) | `17 MB` Go shell + `27 MB` `libcc_switch_domain.dylib` (`44 MB` total) | `-5 MB` combined |

### 2. Rung 2 Zero-Tauri Domain `cdylib` (`gouri-domain-bridge/`) — Full Accounting

When modifying Rust domain logic inside `src-tauri/src/` (or building `libcc_switch_domain.dylib` from scratch on a clean machine):

| Metric | Rust Tauri v2 Release (`src-tauri/`) | Zero-Tauri Domain `cdylib` (`gouri-domain-bridge/`) |
| --- | --- | --- |
| Clean release build (12-core unthrottled) | `175.966 s` | `81.0 s` (**2.17× faster**, no Tauri/WRY/TAO/WebKit stack) |
| Build `target/` disk footprint | `4.76 GiB` (debug) / `4.13 GiB` (release) | `2.37 GiB` (`2,481,848 KB`) |
| Output artifact size | `49 MB` binary | `27 MB` (`28.5 MB`) `.dylib` |
| Tauri / WRY / TAO / WebKit / Cocoa GUI deps | Linked directly | **0** (`cargo tree` verified) |

In multi-worktree workflows where `libcc_switch_domain.dylib` is prebuilt once (or fetched from CI artifact cache) and shared across worktrees, all shell, IPC, plugin, packaging, and frontend worktrees incur **0 Cargo rebuilds** and **0 per-worktree `target/` directories**, sharing only the `137.5 MiB` Go build cache.

## Verification Results

- **Zero `src/` diff:** `git diff --name-only -- src/` -> empty (`0` lines changed)
- **Zero Cgo:** `CGO_ENABLED=0 go vet ./...` -> 0 warnings, 0 errors; zero `import "C"`
- **Go unit & bridge parity tests:** `CGO_ENABLED=0 go test -v ./...` -> `PASS (0.097s)` verifying `373/373` registered domain commands, native Gouri `v0.3.0` plugins (`app`, `log`, `autostart`), real SQLite provider CRUD + active-provider delete protection, and deterministic `ERR_UNKNOWN_COMMAND` handling in an isolated temp `HOME`.
- **Signed `.app` bundle:** `codesign --verify --deep --strict "CC Switch.app"` -> `PASS`
- **Live macOS `WKWebView` isolated-HOME probe (`HOME=/tmp/cc-switch-clean-home`):**
  - Traversed tabs: Claude Code, Codex, Gemini CLI, MCP, Prompts, Settings
  - `uncaughtJsErrors`: `0`
  - `consoleErrors`: `0`
  - `consoleWarnings`: `0`
  - `errorBoundaries`: `0`
  - `errorToasts`: `0`
  - `brokenImages`: `0`
  - Retina screenshot (`cc-switch-gouri-live.png`): visually inspected and verified free of personal/secret data.
