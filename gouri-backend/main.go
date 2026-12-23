package main

import (
	"context"
	"encoding/base64"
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
	"github.com/choism4/gouri/pkg/runtime"
)

type serializedMenuItem struct {
	Kind    string               `json:"kind"`
	ID      string               `json:"id,omitempty"`
	Text    string               `json:"text,omitempty"`
	Enabled bool                 `json:"enabled,omitempty"`
	Checked bool                 `json:"checked,omitempty"`
	Items   []serializedMenuItem `json:"items,omitempty"`
}

type appSink struct {
	mu              sync.RWMutex
	app             core.App
	bridge          *DomainBridge
	trayIcon        *tray.TrayIcon
	siPlugin        *single_instance.Plugin
	winStatePlugin  *window_state.Plugin
	currentMenu     *menu.Menu
	submenus        map[string]*menu.Submenu
	menuOnLeftClick bool
	winOps          chan WindowOp
}

func newAppSink() *appSink {
	return &appSink{
		submenus:        make(map[string]*menu.Submenu),
		menuOnLeftClick: false,
		winOps:          make(chan WindowOp, 64),
	}
}

func (s *appSink) attach(app core.App, bridge *DomainBridge, trayIcon *tray.TrayIcon, siPlugin *single_instance.Plugin, winState *window_state.Plugin) {
	s.mu.Lock()
	s.app = app
	s.bridge = bridge
	s.trayIcon = trayIcon
	s.siPlugin = siPlugin
	s.winStatePlugin = winState
	s.mu.Unlock()
	go s.runWindowOps()
}

func (s *appSink) runWindowOps() {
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
			if wc, ok := app.(plugin.WindowController); ok {
				_ = wc.ShowWindow(label)
			}
		case "hide":
			if wc, ok := app.(plugin.WindowController); ok {
				_ = wc.HideWindow(label)
			}
		case "focus":
			if wfc, ok := app.(plugin.WindowFocusController); ok {
				_ = wfc.FocusWindow(label)
			}
		case "unminimize":
			if wsc, ok := app.(plugin.WindowStateController); ok {
				_ = wsc.UnminimizeWindow(label)
			}
		case "close":
			if wc, ok := app.(plugin.WindowController); ok {
				_ = wc.CloseWindow(label)
			}
		case "set_title":
			if wc, ok := app.(plugin.WindowController); ok {
				_ = wc.SetWindowTitle(label, op.Title)
			}
		case "set_theme":
			if wtc, ok := app.(plugin.WindowThemeController); ok {
				_ = wtc.SetWindowTheme(label, op.Theme)
			}
		case "set_decorations":
			if op.Decorations != nil {
				if wcc, ok := app.(plugin.WindowChromeController); ok {
					_ = wcc.SetWindowDecorations(label, *op.Decorations)
				}
			}
		}
	}
}

func (s *appSink) Emit(target, event string, payload any) {
	s.mu.RLock()
	app := s.app
	s.mu.RUnlock()
	if app == nil || event == "" {
		return
	}
	if target != "" && target != "*" {
		if wec, ok := app.(plugin.WindowEventController); ok {
			_ = wec.EmitTo(target, event, payload)
			return
		}
	}
	_ = app.Emit(event, payload)
}

// DeliverChannel dispatches a streaming channel payload strictly to its originating window label.
func (s *appSink) DeliverChannel(targetWindow string, id uint64, data json.RawMessage) {
	s.mu.RLock()
	app := s.app
	s.mu.RUnlock()
	if app == nil || id == 0 {
		return
	}
	if strings.TrimSpace(targetWindow) == "" {
		targetWindow = core.DefaultWindowLabel
	}
	payload := string(data)
	if strings.TrimSpace(payload) == "" {
		payload = "null"
	}
	js := fmt.Sprintf("if(typeof window.__gouri_cb_%d==='function'){window.__gouri_cb_%d(%s);}", id, id, payload)
	_ = platformEvalWindow(app, targetWindow, js)
}

func (s *appSink) HandleWindowOp(op WindowOp) {
	select {
	case s.winOps <- op:
	default:
	}
}

func (s *appSink) buildMenuItemsLocked(raw []serializedMenuItem) []menu.Item {
	out := make([]menu.Item, 0, len(raw))
	for _, it := range raw {
		switch it.Kind {
		case "separator":
			out = append(out, menu.NewPredefinedMenuItem(menu.PredefinedSeparator, ""))
		case "item":
			enabled := it.Enabled
			out = append(out, menu.NewMenuItem(menu.MenuItemOptions{
				ID:      it.ID,
				Text:    it.Text,
				Enabled: &enabled,
			}))
		case "check":
			enabled := it.Enabled
			out = append(out, menu.NewCheckMenuItem(menu.CheckMenuItemOptions{
				ID:      it.ID,
				Text:    it.Text,
				Enabled: &enabled,
				Checked: it.Checked,
			}))
		case "submenu":
			children := s.buildMenuItemsLocked(it.Items)
			sub := menu.NewSubmenu(menu.SubmenuOptions{
				ID:    it.ID,
				Text:  it.Text,
				Items: children,
			})
			if it.ID != "" {
				s.submenus[it.ID] = sub
			}
			out = append(out, sub)
		}
	}
	return out
}

func (s *appSink) HandleTrayMenu(payload json.RawMessage) {
	var parsed struct {
		ID    string               `json:"id"`
		Items []serializedMenuItem `json:"items"`
	}
	if json.Unmarshal(payload, &parsed) != nil {
		return
	}

	s.mu.Lock()
	ti := s.trayIcon
	if ti == nil {
		s.mu.Unlock()
		return
	}
	s.submenus = make(map[string]*menu.Submenu)
	if len(parsed.Items) == 0 {
		s.currentMenu = nil
		s.mu.Unlock()
		_ = ti.SetMenu(nil)
		return
	}
	items := s.buildMenuItemsLocked(parsed.Items)
	m := menu.New(menu.MenuOptions{ID: "cc_switch_tray_menu", Items: items})
	s.currentMenu = m
	attachMenu := s.menuOnLeftClick
	s.mu.Unlock()

	if attachMenu {
		_ = ti.SetMenu(m)
	} else {
		// In popover mode keep left-click free for tray-panel while preserving context menu on right-click.
		_ = ti.SetMenu(nil)
	}
}

func (s *appSink) HandleTraySubmenuText(payload json.RawMessage) {
	var parsed struct {
		ID   string `json:"id"`
		Text string `json:"text"`
	}
	if json.Unmarshal(payload, &parsed) != nil || parsed.ID == "" {
		return
	}
	s.mu.RLock()
	sub := s.submenus[parsed.ID]
	s.mu.RUnlock()
	if sub != nil {
		_ = sub.SetText(parsed.Text)
	}
}

func (s *appSink) HandleTrayIcon(payload json.RawMessage) {
	var parsed struct {
		PNGBase64 *string `json:"pngBase64"`
	}
	if json.Unmarshal(payload, &parsed) != nil {
		return
	}
	s.mu.RLock()
	ti := s.trayIcon
	s.mu.RUnlock()
	if ti == nil {
		return
	}
	if parsed.PNGBase64 == nil || *parsed.PNGBase64 == "" {
		_ = ti.SetIcon(nil)
		return
	}
	if pngBytes, err := base64.StdEncoding.DecodeString(*parsed.PNGBase64); err == nil && len(pngBytes) > 0 {
		_ = ti.SetIcon(pngBytes)
	}
}

func (s *appSink) HandleTrayTemplate(payload json.RawMessage) {
	var parsed struct {
		Template bool `json:"template"`
	}
	if json.Unmarshal(payload, &parsed) != nil {
		return
	}
	s.mu.RLock()
	ti := s.trayIcon
	s.mu.RUnlock()
	if ti != nil {
		_ = ti.SetIconAsTemplate(parsed.Template)
	}
}

func (s *appSink) HandleTrayTooltip(payload json.RawMessage) {
	var parsed struct {
		Tooltip *string `json:"tooltip"`
	}
	if json.Unmarshal(payload, &parsed) != nil {
		return
	}
	s.mu.RLock()
	ti := s.trayIcon
	s.mu.RUnlock()
	if ti != nil {
		tip := ""
		if parsed.Tooltip != nil {
			tip = *parsed.Tooltip
		}
		_ = ti.SetTooltip(tip)
	}
}

func (s *appSink) HandleTrayLeftClick(payload json.RawMessage) {
	var parsed struct {
		MenuOnLeftClick bool `json:"menuOnLeftClick"`
	}
	if json.Unmarshal(payload, &parsed) != nil {
		return
	}
	s.mu.Lock()
	s.menuOnLeftClick = parsed.MenuOnLeftClick
	ti := s.trayIcon
	curMenu := s.currentMenu
	s.mu.Unlock()

	if ti == nil {
		return
	}
	if parsed.MenuOnLeftClick && curMenu != nil {
		_ = ti.SetMenu(curMenu)
	} else {
		_ = ti.SetMenu(nil)
	}
}

func (s *appSink) DestroySingleInstance() {
	s.mu.RLock()
	si := s.siPlugin
	s.mu.RUnlock()
	if si != nil {
		_ = si.Close()
	}
}

func loadConfig() (core.Config, error) {
	if exe, err := os.Executable(); err == nil {
		dir := filepath.Dir(exe)
		for _, path := range []string{
			filepath.Join(dir, "..", "Resources", "gouri.conf.json"),
			filepath.Join(dir, "gouri.conf.json"),
		} {
			if _, err := os.Stat(path); err == nil {
				return core.LoadConfig(path)
			}
		}
	}
	return core.ParseConfig(embeddedConfig)
}

func scopedAllowedDirs() []string {
	homeDir, err := os.UserHomeDir()
	var dirs []string
	if err == nil && homeDir != "" {
		subDirs := []string{
			".cc-switch",
			".claude",
			".codex",
			".gemini",
			".opencode",
			".openclaw",
			".kimi",
			".qoder",
			".codebuddy",
			".config",
		}
		for _, sub := range subDirs {
			dirs = append(dirs, filepath.Join(homeDir, sub))
		}
	}
	if tmp := os.TempDir(); tmp != "" {
		dirs = append(dirs, tmp)
	}
	return dirs
}

func buildAssetRouter(cfg core.Config, devMode bool) (*protocol.Router, error) {
	csp := strings.TrimSpace(cfg.App.Security.CSP)
	var extraOpts []protocol.RouterOption
	if csp != "" {
		extraOpts = append(extraOpts, protocol.WithCSP(csp))
	}
	if !devMode && cfg.Assets != nil {
		var fsOpts []protocol.FSOption
		fsOpts = append(fsOpts, protocol.WithSPAFallback(true))
		if csp != "" {
			fsOpts = append(fsOpts, protocol.WithHeaders(map[string]string{
				"Content-Security-Policy": csp,
			}))
		}
		extraOpts = append(extraOpts, protocol.WithAssetProvider(protocol.NewFSAssetProvider(cfg.Assets, fsOpts...)))
	}
	return protocol.NewFromConfig(cfg, devMode, nil, extraOpts...)
}

func buildAppIPCPolicy(domainCommands []string, includeProbe bool) (*ipc.IPCPolicy, error) {
	defaultRule, err := ipc.ParseTauriCapabilityJSON(embeddedDefaultCap)
	if err != nil {
		return nil, fmt.Errorf("parse capabilities/default.json: %w", err)
	}
	trayRule, err := ipc.ParseTauriCapabilityJSON(embeddedTrayPanelCap)
	if err != nil {
		return nil, fmt.Errorf("parse capabilities/tray-panel.json: %w", err)
	}

	defaultRule.ID = "default"
	defaultRule.Local = true
	defaultRule.AllowGlobalBridge = true
	for _, cmd := range domainCommands {
		if trimmed := strings.TrimSpace(cmd); trimmed != "" {
			defaultRule.AllowedCommands = append(defaultRule.AllowedCommands, trimmed)
		}
	}
	// "Open folder" buttons go through the Rust domain and handleHostOp.
	defaultRule.AllowedCommands = append(defaultRule.AllowedCommands, "plugin:opener|open_path")
	if includeProbe {
		defaultRule.AllowedCommands = append(defaultRule.AllowedCommands, "__gouri_cuj_report")
	}
	// Upstream capabilities/default.json does not grant plugin:fs or arbitrary shell execution.
	defaultRule.DeniedCommands = []string{"plugin:fs|*", "plugin:shell|execute", "plugin:shell|spawn"}

	trayRule.ID = "tray-panel"
	trayRule.Local = true
	trayRule.AllowGlobalBridge = true
	trayRule.AllowedCommands = append(trayRule.AllowedCommands,
		"tray_panel_*",
		"get_settings",
		"get_init_error",
		"get_usage_summary",
		"get_usage_trends",
		"get_usage_first_date",
		"get_usage_by_app",
		"queryProviderUsage",
	)
	// These denials are for the tray panel only. A rule read from a capability
	// file denies its commands in all windows.
	trayRule.DenyAllWindows = false
	trayRule.DeniedCommands = []string{
		"plugin:fs|*",
		"plugin:shell|*",
		"plugin:opener|*",
		"plugin:dialog|*",
		"plugin:updater|*",
		"plugin:process|*",
		"delete_*",
		"import_*",
		"export_*",
	}

	return &ipc.IPCPolicy{
		DefaultDeny: true,
		Rules:       []ipc.CapabilityRule{defaultRule, trayRule},
	}, nil
}

// noAutoUpdate answers in place of the domain library, so that the page offers
// no update.
func noAutoUpdate(context.Context, json.RawMessage) (any, error) {
	return map[string]any{"supported": false, "enabled": false, "downloading": false, "ready": nil, "routingInUse": false}, nil
}

func registerPlugins(
	router *ipc.Router,
	cfg core.Config,
	app core.App,
	bridge *DomainBridge,
	logger *slog.Logger,
) (*gourilog.Plugin, *menu.Plugin, *tray.Plugin, *deep_link.Plugin, *updater.Plugin, *window_state.Plugin, *single_instance.Plugin, error) {
	homeDir, _ := os.UserHomeDir()
	logPath := filepath.Join(homeDir, ".cc-switch", "logs", "cc-switch.log")

	var ctrl plugin.WindowController
	if wc, ok := app.(plugin.WindowController); ok {
		ctrl = wc
	}
	allowedDirs := scopedAllowedDirs()
	if err := plugin.RegisterAllOnRouter(router,
		plugin.WithAppConfig(cfg),
		plugin.WithWindowController(ctrl),
		plugin.WithAllowedDirs(allowedDirs...),
	); err != nil {
		return nil, nil, nil, nil, nil, nil, nil, fmt.Errorf("register builtin plugins: %w", err)
	}

	logPlugin := gourilog.New(
		gourilog.WithLevel(gourilog.LevelInfo),
		gourilog.WithFile(logPath, 20*1024*1024, 4),
	)
	if err := logPlugin.RegisterOnRouter(router); err != nil {
		return nil, nil, nil, nil, nil, nil, nil, fmt.Errorf("register log plugin: %w", err)
	}

	menuPlugin := menu.NewPlugin()
	if err := menuPlugin.RegisterOnRouter(router); err != nil {
		return nil, nil, nil, nil, nil, nil, nil, fmt.Errorf("register menu plugin: %w", err)
	}

	trayPlugin := tray.NewPlugin(tray.WithMenuPlugin(menuPlugin))
	if err := trayPlugin.RegisterOnRouter(router); err != nil {
		return nil, nil, nil, nil, nil, nil, nil, fmt.Errorf("register tray plugin: %w", err)
	}

	autostartPlugin := autostart.New(
		autostart.WithIdentifier(cfg.Identifier),
		autostart.WithAppName(cfg.ProductName),
	)
	if err := autostartPlugin.RegisterOnRouter(router); err != nil {
		return nil, nil, nil, nil, nil, nil, nil, fmt.Errorf("register autostart plugin: %w", err)
	}

	deepLinkPlugin := deep_link.New(
		deep_link.WithIdentifier(cfg.Identifier),
		deep_link.WithAppName(cfg.ProductName),
		deep_link.WithSchemes("ccswitch"),
		deep_link.WithStartupArgs(os.Args[1:]),
	)
	if err := deepLinkPlugin.RegisterOnRouter(router); err != nil {
		return nil, nil, nil, nil, nil, nil, nil, fmt.Errorf("register deep-link plugin: %w", err)
	}

	updaterOpts := []updater.Option{
		updater.WithCurrentVersion(cfg.Version),
		updater.WithInstaller(updater.NewBundleInstaller(updater.CurrentAppBundlePath(), true)),
		updater.WithChannelSenderResolver(func(ctx context.Context) ipc.ChannelSender {
			target := ipc.WindowLabelFromContext(ctx)
			return ipc.ChannelSenderFunc(func(js string) error {
				return platformEvalWindow(app, target, js)
			})
		}),
	}
	// No endpoints: the servers of the original project would offer the original
	// application. New versions of this port are on its own release page.
	router.Bind("get_auto_update_status", noAutoUpdate)
	updaterPlugin := updater.New(updaterOpts...)
	if err := updaterPlugin.RegisterOnRouter(router); err != nil {
		return nil, nil, nil, nil, nil, nil, nil, fmt.Errorf("register updater plugin: %w", err)
	}

	winStatePlugin := window_state.New(
		window_state.WithAppIdentifier(cfg.Identifier),
		window_state.WithWindowController(ctrl),
		window_state.WithDenylist("tray-panel"),
	)
	if err := winStatePlugin.RegisterOnRouter(router); err != nil {
		return nil, nil, nil, nil, nil, nil, nil, fmt.Errorf("register window-state plugin: %w", err)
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
			if wc, ok := app.(plugin.WindowController); ok {
				platformSetActivationPolicy(app, "regular", true)
				_ = wc.ShowWindow(core.DefaultWindowLabel)
			}
			if wfc, ok := app.(plugin.WindowFocusController); ok {
				_ = wfc.FocusWindow(core.DefaultWindowLabel)
			}
		}),
	)

	return logPlugin, menuPlugin, trayPlugin, deepLinkPlugin, updaterPlugin, winStatePlugin, siPlugin, nil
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
	if err := runtime.RaiseFileDescriptorLimit(10240); err != nil {
		logger.Warn("raise_rlimit_nofile_warning", "error", err.Error())
	}

	cfg, err := loadConfig()
	if err != nil {
		logger.Error("config_load_failed", "error", err.Error())
		os.Exit(1)
	}
	cfg.Assets = frontendFS()

	devMode := runtime.IsDevelopment()
	if override := strings.TrimSpace(os.Getenv("GOURI_DEV_URL")); devMode && override != "" {
		cfg.Build.DevURL = override
	}
	probeOut := strings.TrimSpace(os.Getenv("GOURI_CUJ_PROBE_OUT"))

	router := ipc.NewRouter()
	sink := newAppSink()

	bridge, err := OpenDomainBridge(router, sink)
	if err != nil {
		logger.Error("domain_bridge_open_failed", "error", err.Error())
		os.Exit(1)
	}

	policy, err := buildAppIPCPolicy(bridge.ListCommands(), probeOut != "")
	if err != nil {
		logger.Error("ipc_policy_build_failed", "error", err.Error())
		os.Exit(1)
	}
	router.SetPolicy(policy)

	// Route domain commands to Rust C-ABI bridge after IPCPolicy enforcement.
	router.SetFallback(func(ctx context.Context, cmd string, args json.RawMessage) (any, error) {
		return bridge.InvokeWindow(ipc.WindowLabelFromContext(ctx), cmd, args)
	})

	assetRouter, err := buildAssetRouter(cfg, devMode)
	if err != nil {
		logger.Error("asset_router_failed", "error", err.Error())
		os.Exit(1)
	}

	var app core.App
	var winStatePlugin *window_state.Plugin
	var bridgeInited bool
	var initialRestoreDone sync.Once
	var cujProbeStarted sync.Once

	opts := []runtime.AppOption{
		runtime.WithLogger(logger),
		runtime.WithInitScript(ipc.BridgeScript()),
		runtime.WithIPCPolicy(policy),
		runtime.WithProtocolHandler("gouri", func(ctx context.Context, method, rawURL string, headers map[string]string, body []byte) (int, map[string]string, []byte) {
			resp := assetRouter.Handle(ctx, method, rawURL, headers, body)
			return resp.StatusCode, resp.Headers, resp.Data
		}),
		runtime.WithRouter(func(ctx context.Context, raw []byte) (string, error) {
			resp := router.HandleRaw(ctx, raw)
			return ipc.FormatResolveJS(resp)
		}),
		runtime.WithMenu(core.DefaultMenu(cfg.ProductName)),
		runtime.WithOnWindowFocusChanged(func(label string, focused bool) {
			if bridgeInited {
				bridge.HandleWindowFocus(label, focused)
			}
		}),
		runtime.WithOnWindowCloseRequested(func(label string) bool {
			if label == core.DefaultWindowLabel && bridgeInited {
				st := bridge.GetStartupState()
				if st.MinimizeToTrayOnClose {
					if winStatePlugin != nil {
						_ = winStatePlugin.SaveWindowState(window_state.FlagSize | window_state.FlagPosition | window_state.FlagMaximized)
					}
					if wc, ok := app.(plugin.WindowController); ok {
						_ = wc.HideWindow(label)
					}
					platformSetActivationPolicy(app, "accessory", false)
					_ = app.Emit("main-window-visibility-changed", false)
					return false
				}
			}
			return true
		}),
		runtime.WithOnExitRequested(func() bool {
			if winStatePlugin != nil {
				_ = winStatePlugin.SaveWindowState(window_state.FlagSize | window_state.FlagPosition | window_state.FlagMaximized)
			}
			if bridgeInited {
				bridge.Shutdown()
			}
			return true
		}),
		runtime.WithOnOpenURLs(func(urls []string) {
			if !bridgeInited {
				return
			}
			for _, u := range urls {
				if strings.HasPrefix(u, "ccswitch://") {
					bridge.HandleDeepLink(u)
				}
			}
		}),
		runtime.WithOnReopen(func(hasVisibleWindows bool) bool {
			if app != nil && !hasVisibleWindows {
				platformSetActivationPolicy(app, "regular", true)
				if wc, ok := app.(plugin.WindowController); ok {
					_ = wc.ShowWindow(core.DefaultWindowLabel)
				}
				if wfc, ok := app.(plugin.WindowFocusController); ok {
					_ = wfc.FocusWindow(core.DefaultWindowLabel)
				}
				_ = app.Emit("main-window-visibility-changed", true)
			}
			return true
		}),
		runtime.WithOnPageLoad(func(ev runtime.PageLoadEvent) {
			if ev.Event == runtime.PageLoadFinished && ev.WindowLabel == core.DefaultWindowLabel {
				initialRestoreDone.Do(func() {
					if !bridgeInited {
						return
					}
					st := bridge.GetStartupState()
					if !st.DBVersionTooNew && (st.SilentStartup || st.LightweightMode) {
						platformSetActivationPolicy(app, "accessory", false)
						return
					}
					if winStatePlugin != nil {
						_ = winStatePlugin.RestoreState(core.DefaultWindowLabel, window_state.FlagSize|window_state.FlagPosition|window_state.FlagMaximized)
					}
					platformSetActivationPolicy(app, "regular", true)
					if wc, ok := app.(plugin.WindowController); ok {
						_ = wc.ShowWindow(core.DefaultWindowLabel)
					}
					if wfc, ok := app.(plugin.WindowFocusController); ok {
						_ = wfc.FocusWindow(core.DefaultWindowLabel)
					}
				})
				if probeOut != "" {
					cujProbeStarted.Do(func() {
						logger.Info("cuj_probe_started")
						go runCUJProbe(app, logger)
					})
				}
			}
		}),
	}
	if probeOut != "" {
		opts = append(opts, runtime.WithInitScript(cujProbeInitScript))
	}
	for _, arg := range os.Args[1:] {
		if arg == "--smoke-test" {
			opts = append(opts, runtime.WithSmokeTest(10*time.Second))
			break
		}
	}
	if os.Getenv("GOURI_SMOKE_TEST") == "1" {
		opts = append(opts, runtime.WithSmokeTest(10*time.Second))
	}

	app, err = runtime.NewApp(opts...)
	if err != nil {
		logger.Error("app_init_failed", "error", err.Error())
		os.Exit(1)
	}
	if err := app.Configure(cfg); err != nil {
		logger.Error("app_configure_failed", "error", err.Error())
		os.Exit(1)
	}

	logPlugin, _, _, _, _, wsPlugin, siPlugin, err := registerPlugins(router, cfg, app, bridge, logger)
	if err != nil {
		logger.Error("plugin_register_failed", "error", err.Error())
		os.Exit(1)
	}
	winStatePlugin = wsPlugin
	bridge.AttachApp(app, winStatePlugin)
	defer func() { _ = logPlugin.Close() }()

	if probeOut != "" {
		router.Bind("__gouri_cuj_report", func(_ context.Context, args json.RawMessage) (any, error) {
			if err := os.WriteFile(probeOut, args, 0o644); err != nil {
				logger.Error("cuj_probe_write_failed", "error", err.Error())
				return nil, err
			}
			logger.Info("cuj_probe_report_written", "bytes", len(args))
			return true, nil
		})
	}

	// Acquire active single-instance lock BEFORE initializing SQLite/services/schedulers.
	primary, siErr := siPlugin.RegisterAndAcquire(app)
	if siErr != nil {
		logger.Warn("single_instance_acquire_warning", "error", siErr.Error())
	} else if !primary {
		logger.Info("secondary_instance_forwarded_exit")
		return
	}
	defer func() { _ = siPlugin.Close() }()

	// Native system tray icon matching upstream TRAY_ID ("cc-switch").
	trayVisible := true
	trayIcon, trayErr := tray.New(tray.Options{
		ID:      "cc-switch",
		Title:   "CC",
		Tooltip: "CC Switch",
		Visible: &trayVisible,
	})
	if trayErr != nil {
		logger.Warn("tray_init_warning", "error", trayErr.Error())
	} else {
		trayIcon.OnMenuItemClick(func(ev menu.Event) {
			bridge.HandleTrayAction(ev.ID)
		})
		trayIcon.OnClick(func(ev tray.Event) {
			if ev.ButtonState != "Up" && ev.ButtonState != "" {
				return
			}
			platformRecordTrayClick()
			if ev.Button == "Right" {
				sink.mu.RLock()
				curMenu := sink.currentMenu
				sink.mu.RUnlock()
				if curMenu != nil {
					platformPopupTrayMenu(curMenu)
					return
				}
			}
			bridge.HandleTrayIconClick(ev.Button, "Up")
		})
	}

	sink.attach(app, bridge, trayIcon, siPlugin, winStatePlugin)

	// Initialize domain database, startup migrations, recovery passes, and schedulers.
	if err := bridge.Init(cfg, os.Args[1:]); err != nil {
		logger.Error("domain_bridge_init_failed", "error", err.Error())
		os.Exit(1)
	}
	bridgeInited = true
	logger.Info("domain_bridge_ready", "commands", bridge.CommandCount())

	for _, arg := range os.Args[1:] {
		if strings.HasPrefix(arg, "ccswitch://") {
			bridge.HandleDeepLink(arg)
		}
	}

	// Populate initial tray menu & respect show_in_tray setting.
	st := bridge.GetStartupState()
	if trayIcon != nil {
		_ = trayIcon.SetVisible(st.ShowInTray)
	}
	go func() {
		time.Sleep(150 * time.Millisecond)
		_, _ = bridge.InvokeWindow(core.DefaultWindowLabel, "update_tray_menu", nil)
	}()

	if err := app.Run(); err != nil {
		logger.Error("app_run_failed", "error", err.Error())
		os.Exit(1)
	}
}

func runCUJProbe(app core.App, logger *slog.Logger) {
	// Wait briefly for the SPA to mount after PageLoadFinished before clicking tabs.
	time.Sleep(1500 * time.Millisecond)
	err := platformEvalWindow(app, core.DefaultWindowLabel, `(async function(){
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
		let probeError = '';
		const visited = [];
		try {
			const deadline = Date.now() + 30000;
			while (Date.now() < deadline && (!window.__GOURI_CUJ_PROBE__ || document.querySelectorAll('button').length === 0)) {
				await wait(500);
			}
			clickBtn('Skip');
			await wait(400);
			const tabs = ['Codex', 'Gemini CLI', 'MCP', 'Prompts', 'Settings', 'Back', 'Claude Code'];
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
		} catch (err) {
			probeError = String(err && err.message ? err.message : err);
		}
		if (window.__GOURI_CUJ_PROBE__ && window.__GOURI_INTERNALS__) {
			const r = window.__GOURI_CUJ_PROBE__.collect();
			r.visitedTabs = visited;
			if (probeError) r.probeError = probeError;
			await window.__GOURI_INTERNALS__.invoke('__gouri_cuj_report', r);
		}
	})();`)
	if err != nil {
		logger.Error("cuj_probe_eval_failed", "error", err.Error())
	}
}
