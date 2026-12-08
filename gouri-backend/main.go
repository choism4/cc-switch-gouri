//go:build darwin

package main

import (
	"context"
	"encoding/json"
	"fmt"
	"log/slog"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"time"

	"github.com/choism4/gouri/pkg/core"
	"github.com/choism4/gouri/pkg/ipc"
	"github.com/choism4/gouri/pkg/plugin"
	"github.com/choism4/gouri/pkg/plugin/autostart"
	"github.com/choism4/gouri/pkg/plugin/deep_link"
	gourilog "github.com/choism4/gouri/pkg/plugin/log"
	"github.com/choism4/gouri/pkg/plugin/menu"
	"github.com/choism4/gouri/pkg/plugin/single_instance"
	"github.com/choism4/gouri/pkg/plugin/tray"
	"github.com/choism4/gouri/pkg/plugin/updater"
	"github.com/choism4/gouri/pkg/plugin/window_state"
	"github.com/choism4/gouri/pkg/protocol"
	"github.com/choism4/gouri/pkg/runtime/darwin"
)

type darwinSink struct {
	mu       sync.RWMutex
	app      *darwin.App
	trayIcon *tray.TrayIcon
	winOps   chan WindowOp
	bridge   *DomainBridge
}

func newDarwinSink() *darwinSink {
	return &darwinSink{
		winOps: make(chan WindowOp, 64),
	}
}

func (s *darwinSink) attach(app *darwin.App, bridge *DomainBridge, trayIcon *tray.TrayIcon) {
	s.mu.Lock()
	s.app = app
	s.bridge = bridge
	s.trayIcon = trayIcon
	s.mu.Unlock()
	go s.runWindowOps()
}

func (s *darwinSink) runWindowOps() {
	for op := range s.winOps {
		s.mu.RLock()
		app := s.app
		s.mu.RUnlock()
		if app == nil {
			continue
		}
		label := op.Label
		if label == "" {
			label = core.DefaultWindowLabel
		}
		switch op.Op {
		case "show":
			_ = app.ShowWindow(label)
		case "hide":
			_ = app.HideWindow(label)
		case "focus":
			_ = app.FocusWindow(label)
		case "unminimize":
			_ = app.UnminimizeWindow(label)
		case "close":
			_ = app.CloseWindow(label)
		case "set_title":
			_ = app.SetWindowTitle(label, op.Title)
		case "set_theme":
			_ = app.SetWindowTheme(label, op.Theme)
		case "set_decorations":
			if op.Decorations != nil {
				_ = app.SetWindowDecorations(label, *op.Decorations)
			}
		}
	}
}

func (s *darwinSink) Emit(target, event string, payload any) {
	s.mu.RLock()
	app := s.app
	s.mu.RUnlock()
	if app == nil || event == "" {
		return
	}
	if target != "" && target != "*" {
		_ = app.EmitTo(target, event, payload)
		return
	}
	_ = app.Emit(event, payload)
}

func (s *darwinSink) DeliverChannel(id uint64, data json.RawMessage) {
	s.mu.RLock()
	app := s.app
	s.mu.RUnlock()
	if app == nil || id == 0 {
		return
	}
	w, ok := app.WindowByLabel(core.DefaultWindowLabel)
	if !ok {
		return
	}
	payload := string(data)
	if strings.TrimSpace(payload) == "" {
		payload = "null"
	}
	js := fmt.Sprintf("if(typeof window.__gouri_cb_%d==='function'){window.__gouri_cb_%d(%s);}", id, id, payload)
	_ = w.Eval(js)
}

func (s *darwinSink) HandleWindowOp(op WindowOp) {
	select {
	case s.winOps <- op:
	default:
	}
}

func (s *darwinSink) HandleTrayRefresh(snapshot json.RawMessage) {
	s.mu.RLock()
	ti := s.trayIcon
	app := s.app
	bridge := s.bridge
	s.mu.RUnlock()
	if ti == nil || app == nil {
		return
	}
	var parsed struct {
		Apps []struct {
			App       string `json:"app"`
			CurrentID string `json:"currentId"`
			Providers []struct {
				ID        string `json:"id"`
				Name      string `json:"name"`
				IsCurrent bool   `json:"isCurrent"`
			} `json:"providers"`
		} `json:"apps"`
	}
	if json.Unmarshal(snapshot, &parsed) != nil {
		return
	}
	items := make([]menu.Item, 0, 12)
	items = append(items, menu.NewMenuItem(menu.MenuItemOptions{ID: "tray_show_main", Text: "Show CC Switch"}))
	items = append(items, menu.NewPredefinedMenuItem(menu.PredefinedSeparator, ""))
	for _, a := range parsed.Apps {
		if len(a.Providers) == 0 {
			continue
		}
		subItems := make([]menu.Item, 0, len(a.Providers))
		for _, p := range a.Providers {
			itemID := fmt.Sprintf("switch:%s:%s", a.App, p.ID)
			subItems = append(subItems, menu.NewCheckMenuItem(menu.CheckMenuItemOptions{
				ID:      itemID,
				Text:    p.Name,
				Checked: p.IsCurrent,
			}))
		}
		subTitle := strings.ToUpper(a.App[:1]) + a.App[1:]
		items = append(items, menu.NewSubmenu(menu.SubmenuOptions{
			ID:    "tray_app_" + a.App,
			Text:  subTitle,
			Items: subItems,
		}))
	}
	items = append(items, menu.NewPredefinedMenuItem(menu.PredefinedSeparator, ""))
	items = append(items, menu.NewMenuItem(menu.MenuItemOptions{ID: "tray_quit", Text: "Quit CC Switch", Accelerator: "CmdOrCtrl+Q"}))

	m := menu.New(menu.MenuOptions{ID: "cc_switch_tray_menu", Items: items})
	ti.OnMenuItemClick(func(ev menu.Event) {
		switch {
		case ev.ID == "tray_show_main":
			_ = app.ShowWindow(core.DefaultWindowLabel)
			_ = app.FocusWindow(core.DefaultWindowLabel)
		case ev.ID == "tray_quit":
			if bridge != nil {
				bridge.Shutdown()
			}
			app.Quit()
		case strings.HasPrefix(ev.ID, "switch:") && bridge != nil:
			parts := strings.SplitN(strings.TrimPrefix(ev.ID, "switch:"), ":", 2)
			if len(parts) == 2 {
				raw, _ := json.Marshal(map[string]any{"app": parts[0], "id": parts[1]})
				_, _ = bridge.InvokeWindow(core.DefaultWindowLabel, "switch_provider", raw)
				_ = app.Emit("provider-switched", map[string]any{"appType": parts[0], "providerId": parts[1]})
			}
		}
	})
	_ = ti.SetMenu(m)
}

func loadConfig() (core.Config, error) {
	candidates := []string{"gouri.conf.json"}
	if exe, err := os.Executable(); err == nil {
		dir := filepath.Dir(exe)
		candidates = append(candidates,
			filepath.Join(dir, "gouri.conf.json"),
			filepath.Join(dir, "..", "Resources", "gouri.conf.json"),
		)
	}
	for _, path := range candidates {
		if _, err := os.Stat(path); err == nil {
			return core.LoadConfig(path)
		}
	}
	return core.ParseConfig(embeddedConfig)
}

func registerPlugins(router *ipc.Router, cfg core.Config, app *darwin.App, bridge *DomainBridge, logger *slog.Logger) (*gourilog.Plugin, *menu.Plugin, *tray.Plugin, *deep_link.Plugin, error) {
	homeDir, _ := os.UserHomeDir()
	logPath := filepath.Join(homeDir, ".cc-switch", "logs", "cc-switch.log")

	var ctrl plugin.WindowController
	if app != nil {
		ctrl = app
	}
	if err := plugin.RegisterAllOnRouter(router,
		plugin.WithAppConfig(cfg),
		plugin.WithWindowController(ctrl),
	); err != nil {
		return nil, nil, nil, nil, fmt.Errorf("register builtin plugins: %w", err)
	}

	logPlugin := gourilog.New(
		gourilog.WithLevel(gourilog.LevelInfo),
		gourilog.WithFile(logPath, 20*1024*1024, 4),
	)
	if err := logPlugin.RegisterOnRouter(router); err != nil {
		return nil, nil, nil, nil, fmt.Errorf("register log plugin: %w", err)
	}

	menuPlugin := menu.NewPlugin()
	if err := menuPlugin.RegisterOnRouter(router); err != nil {
		return nil, nil, nil, nil, fmt.Errorf("register menu plugin: %w", err)
	}

	trayPlugin := tray.NewPlugin(tray.WithMenuPlugin(menuPlugin))
	if err := trayPlugin.RegisterOnRouter(router); err != nil {
		return nil, nil, nil, nil, fmt.Errorf("register tray plugin: %w", err)
	}

	autostartPlugin := autostart.New(
		autostart.WithIdentifier(cfg.Identifier),
		autostart.WithAppName(cfg.ProductName),
	)
	if err := autostartPlugin.RegisterOnRouter(router); err != nil {
		return nil, nil, nil, nil, fmt.Errorf("register autostart plugin: %w", err)
	}

	deepLinkPlugin := deep_link.New(
		deep_link.WithIdentifier(cfg.Identifier),
		deep_link.WithAppName(cfg.ProductName),
		deep_link.WithSchemes("ccswitch"),
		deep_link.WithStartupArgs(os.Args[1:]),
	)
	if err := deepLinkPlugin.RegisterOnRouter(router); err != nil {
		return nil, nil, nil, nil, fmt.Errorf("register deep-link plugin: %w", err)
	}

	updaterOpts := []updater.Option{
		updater.WithCurrentVersion(cfg.Version),
		updater.WithInstaller(updater.NewBundleInstaller(updater.CurrentAppBundlePath(), true)),
	}
	if cfg.Plugins != nil && cfg.Plugins.Updater != nil {
		updaterOpts = append(updaterOpts, updater.WithConfig(updater.Config{
			PublicKey: cfg.Plugins.Updater.PubKey,
			Endpoints: cfg.Plugins.Updater.Endpoints,
		}))
	}
	updaterPlugin := updater.New(updaterOpts...)
	if err := updaterPlugin.RegisterOnRouter(router); err != nil {
		return nil, nil, nil, nil, fmt.Errorf("register updater plugin: %w", err)
	}

	winStatePlugin := window_state.New(
		window_state.WithAppIdentifier(cfg.Identifier),
		window_state.WithWindowController(ctrl),
		window_state.WithDenylist("tray-panel"),
	)
	if err := winStatePlugin.RegisterOnRouter(router); err != nil {
		return nil, nil, nil, nil, fmt.Errorf("register window-state plugin: %w", err)
	}

	// Single-instance isolation per HOME so isolated-HOME runs never collide with another instance.
	siDir := filepath.Join(homeDir, ".cc-switch", "run")
	_ = os.MkdirAll(siDir, 0o755)
	siPlugin := single_instance.NewPlugin(
		cfg.Identifier,
		single_instance.WithDir(siDir),
		single_instance.WithArgs(os.Args[1:]),
		single_instance.WithOnSecondInstance(func(args []string, _ string) {
			for _, a := range args {
				if strings.HasPrefix(a, "ccswitch://") && bridge != nil {
					bridge.HandleDeepLink(a)
				}
			}
			if app != nil {
				_ = app.ShowWindow(core.DefaultWindowLabel)
				_ = app.FocusWindow(core.DefaultWindowLabel)
			}
		}),
	)
	if app != nil {
		if err := siPlugin.Register(app); err != nil {
			logger.Warn("single_instance_register_warning", "error", err.Error())
		}
	}

	return logPlugin, menuPlugin, trayPlugin, deepLinkPlugin, nil
}

const cujProbeInitScript = `(function() {
  const s = (window.__GOURI_CUJ_PROBE__ = window.__GOURI_CUJ_PROBE__ || {
    jsErrors: [],
    consoleErrors: [],
    consoleWarnings: []
  });
  if (s.installed) return;
  s.installed = true;
  window.addEventListener('error', (e) => s.jsErrors.push(e.message || String(e.error || 'error')));
  window.addEventListener('unhandledrejection', (e) => s.jsErrors.push(String(e.reason || 'unhandledrejection')));
  const ce = console.error.bind(console);
  console.error = (...a) => { s.consoleErrors.push(a.map(String).join(' ')); ce(...a); };
  const cw = console.warn.bind(console);
  console.warn = (...a) => { s.consoleWarnings.push(a.map(String).join(' ')); cw(...a); };
  s.collect = () => {
    const vis = (el) => { const st = getComputedStyle(el), r = el.getBoundingClientRect(); return st.display !== 'none' && st.visibility !== 'hidden' && r.width > 0 && r.height > 0; };
    const ren = (el) => { const st = getComputedStyle(el); return st.display !== 'none' && st.visibility !== 'hidden' && el.getClientRects().length > 0; };
    const errorBoundaries = [...document.querySelectorAll('[data-error-boundary], .error-boundary, [data-testid*="error-boundary"]')].filter(vis).length;
    const errorToasts = [...document.querySelectorAll('[role="alert"], [data-sonner-toast][data-type="error"], .toast-error, .error-banner')].filter((e) => vis(e) && e.textContent.trim()).length;
    const brokenImages = [...document.querySelectorAll('img')].filter((i) => ren(i) && !(i.complete && i.naturalWidth > 0)).length;
    const buttons = [...document.querySelectorAll('button')].filter(vis).map((b) => b.textContent.trim()).filter(Boolean).slice(0, 40);
    const bodyText = (document.body?.innerText || '').trim();
    return {
      title: document.title,
      url: location.href,
      textLen: bodyText.length,
      sampleText: bodyText.slice(0, 600),
      visibleButtons: buttons,
      svgCount: document.querySelectorAll('svg').length,
      imgCount: document.querySelectorAll('img').length,
      uncaughtJsErrors: s.jsErrors.length,
      jsErrors: s.jsErrors.slice(0, 10),
      consoleErrors: s.consoleErrors.length,
      consoleErrorSamples: s.consoleErrors.slice(0, 10),
      consoleWarnings: s.consoleWarnings.length,
      errorBoundaries,
      errorToasts,
      brokenImages
    };
  };
})();`

func main() {
	logger := slog.New(slog.NewJSONHandler(os.Stderr, &slog.HandlerOptions{Level: slog.LevelInfo}))

	cfg, err := loadConfig()
	if err != nil {
		logger.Error("config_load_failed", "error", err.Error())
		os.Exit(1)
	}
	cfg.Assets = frontendFS()

	router := ipc.NewRouter()
	sink := newDarwinSink()

	bridge, err := OpenDomainBridge(router, sink)
	if err != nil {
		logger.Error("domain_bridge_open_failed", "error", err.Error())
		os.Exit(1)
	}
	if err := bridge.Init(cfg); err != nil {
		logger.Error("domain_bridge_init_failed", "error", err.Error())
		os.Exit(1)
	}
	logger.Info("domain_bridge_ready", "commands", bridge.CommandCount())

	// Route all 373 CC Switch domain commands through Zero-Cgo purego.Dlopen fallback
	// while native Gouri v0.3.0 plugins take priority for desktop shell commands.
	router.SetFallback(func(ctx context.Context, cmd string, args json.RawMessage) (any, error) {
		return bridge.InvokeWindow(ipc.WindowLabelFromContext(ctx), cmd, args)
	})

	fsProvider := protocol.NewFSAssetProvider(cfg.Assets, protocol.WithSPAFallback(true))
	assets := protocol.NewRouter(protocol.WithAssetProvider(fsProvider))

	var app *darwin.App
	opts := []darwin.Option{
		darwin.WithLogger(logger),
		darwin.WithInitScript(ipc.BridgeScript()),
		protocol.WithDarwinRouter(assets),
		darwin.WithRouter(func(ctx context.Context, raw []byte) (string, error) {
			resp := router.HandleRaw(ctx, raw)
			return ipc.FormatResolveJS(resp)
		}),
		darwin.WithMenu(core.DefaultMenu(cfg.ProductName)),
		darwin.WithOnOpenURLs(func(urls []string) {
			for _, u := range urls {
				if strings.HasPrefix(u, "ccswitch://") {
					bridge.HandleDeepLink(u)
				}
			}
		}),
		darwin.WithOnReopen(func(_ bool) bool {
			if app != nil {
				_ = app.ShowWindow(core.DefaultWindowLabel)
				_ = app.FocusWindow(core.DefaultWindowLabel)
			}
			return true
		}),
		darwin.WithOnExitRequested(func() bool {
			bridge.Shutdown()
			return true
		}),
	}
	probeOut := strings.TrimSpace(os.Getenv("GOURI_CUJ_PROBE_OUT"))
	if probeOut != "" {
		opts = append(opts, darwin.WithInitScript(cujProbeInitScript))
	}
	opts = append(opts, darwin.SmokeTestOptionsFromEnv()...)

	app, err = darwin.NewApp(opts...)
	if err != nil {
		logger.Error("app_init_failed", "error", err.Error())
		os.Exit(1)
	}
	if err := app.Configure(cfg); err != nil {
		logger.Error("app_configure_failed", "error", err.Error())
		os.Exit(1)
	}

	logPlugin, _, _, _, err := registerPlugins(router, cfg, app, bridge, logger)
	if err != nil {
		logger.Error("plugin_register_failed", "error", err.Error())
		os.Exit(1)
	}
	defer func() { _ = logPlugin.Close() }()

	if probeOut != "" {
		router.Bind("__gouri_cuj_report", func(_ context.Context, args json.RawMessage) (any, error) {
			_ = os.WriteFile(probeOut, args, 0o644)
			return true, nil
		})
	}

	// Native macOS menu bar tray icon (Pure Go Gouri v0.3.0)
	trayVisible := true
	trayIcon, trayErr := tray.New(tray.Options{
		ID:      "main",
		Title:   "CC",
		Tooltip: "CC Switch",
		Visible: &trayVisible,
	})
	if trayErr != nil {
		logger.Warn("tray_init_warning", "error", trayErr.Error())
	}
	sink.attach(app, bridge, trayIcon)

	// Optional automated live WKWebView multi-tab CUJ DOM probe for verification
	if probeOut != "" {
		go func() {
			time.Sleep(3 * time.Second)
			if w, ok := app.WindowByLabel(core.DefaultWindowLabel); ok {
				_ = w.Eval(`(async function(){
					const wait = (ms) => new Promise((r) => setTimeout(r, ms));
					const clickBtn = (match) => {
						const btns = [...document.querySelectorAll('button')];
						const target = btns.find((b) => {
							const t = (b.textContent || '').trim();
							return t === match || t.endsWith(match);
						});
						if (target) { target.click(); return true; }
						return false;
					};
					// Dismiss first-run welcome notice if present
					clickBtn('Skip');
					await wait(400);
					const tabs = ['Codex', 'Gemini CLI', 'MCP', 'Prompts', 'Settings', 'Back', 'Claude Code'];
					const visited = [];
					for (const tab of tabs) {
						if (clickBtn(tab)) {
							await wait(450);
							const snap = window.__GOURI_CUJ_PROBE__.collect();
							visited.push({
								tab,
								textLen: snap.textLen,
								uncaughtJsErrors: snap.uncaughtJsErrors,
								consoleErrors: snap.consoleErrors,
								brokenImages: snap.brokenImages,
								errorBoundaries: snap.errorBoundaries,
								errorToasts: snap.errorToasts
							});
						}
					}
					await wait(400);
					if (window.__GOURI_CUJ_PROBE__ && window.__GOURI_INTERNALS__) {
						const r = window.__GOURI_CUJ_PROBE__.collect();
						r.visitedTabs = visited;
						window.__GOURI_INTERNALS__.invoke('__gouri_cuj_report', r).catch(() => {});
					}
				})();`)
			}
		}()
	}

	// Trigger initial tray menu population from SQLite state
	go func() {
		time.Sleep(300 * time.Millisecond)
		_, _ = bridge.InvokeWindow(core.DefaultWindowLabel, "update_tray_menu", nil)
	}()

	if err := app.Run(); err != nil {
		logger.Error("app_run_failed", "error", err.Error())
		os.Exit(1)
	}
}
