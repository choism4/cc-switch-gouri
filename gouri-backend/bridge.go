package main

import (
	"context"
	"encoding/json"
	"fmt"
	"math"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"sync"
	"unsafe"

	"github.com/choism4/gouri/pkg/core"
	"github.com/choism4/gouri/pkg/ipc"
	"github.com/choism4/gouri/pkg/plugin"
	"github.com/choism4/gouri/pkg/plugin/window_state"
	"github.com/ebitengine/purego"
)

// WindowOp represents a window lifecycle command emitted by the domain bridge.
type WindowOp struct {
	Op          string `json:"op"`
	Label       string `json:"label"`
	Title       string `json:"title,omitempty"`
	Theme       string `json:"theme,omitempty"`
	Decorations *bool  `json:"decorations,omitempty"`
}

// StartupState reflects persisted settings & init flags queried after bridge.Init.
type StartupState struct {
	SilentStartup         bool `json:"silentStartup"`
	LightweightMode       bool `json:"lightweightMode"`
	MinimizeToTrayOnClose bool `json:"minimizeToTrayOnClose"`
	NativeTrayMenu        bool `json:"nativeTrayMenu"`
	UsesNativeMenu        bool `json:"usesNativeMenu"`
	ShowInTray            bool `json:"showInTray"`
	DBVersionTooNew       bool `json:"dbVersionTooNew"`
	StartupDeeplink       bool `json:"startupDeeplink"`
}

// EventSink receives events, channels, tray snapshots/mutations, and window ops from the domain bridge.
type EventSink interface {
	Emit(target, event string, payload any)
	DeliverChannel(targetWindow string, id uint64, data json.RawMessage)
	HandleWindowOp(op WindowOp)
	HandleTrayMenu(payload json.RawMessage)
	HandleTraySubmenuText(payload json.RawMessage)
	HandleTrayIcon(payload json.RawMessage)
	HandleTrayTemplate(payload json.RawMessage)
	HandleTrayTooltip(payload json.RawMessage)
	HandleTrayLeftClick(payload json.RawMessage)
	DestroySingleInstance()
}

// DomainBridge loads the compiled Rust domain shared library strictly without Cgo
// (CGO_ENABLED=0) via ebitengine/purego and dispatches all domain commands.
type DomainBridge struct {
	mu              sync.Mutex
	handle          uintptr
	libC            uintptr
	mallocFn        func(size uintptr) *byte
	freeFn          func(ptr uintptr)
	setEmitFn       func(cb uintptr)
	setHostFn       func(cb uintptr, freeCb uintptr)
	initFn          func(configJSON *byte) int32
	invokeWinFn     func(label *byte, cmd *byte, argsJSON *byte) *byte
	deeplinkFn      func(url *byte) int32
	cmdCountFn      func() int32
	listCmdsFn      func() *byte
	runMainTaskFn   func(taskID uint64) int32
	trayActionFn    func(eventID *byte) int32
	trayClickFn     func(button *byte, state *byte) int32
	windowFocusFn   func(label *byte, focused int32) int32
	startupStateFn  func() *byte
	shutdownFn      func() int32
	bridgeFreeFn    func(ptr *byte)
	emitCbToken     uintptr
	hostCbToken     uintptr
	hostFreeCbToken uintptr

	sink           EventSink
	router         *ipc.Router
	app            core.App
	winStatePlugin *window_state.Plugin
}

// ResolveDomainLibrary locates the native CC Switch domain bridge shared library.
func ResolveDomainLibrary() (string, error) {
	if override := strings.TrimSpace(os.Getenv("GOURI_DOMAIN_LIB")); override != "" {
		if _, err := os.Stat(override); err == nil {
			return override, nil
		}
	}
	if bundled, err := core.ResolveFramework(domainLibName); err == nil {
		return bundled, nil
	}
	candidates := []string{
		filepath.Join("frameworks", domainLibName),
		domainLibName,
	}
	if exe, err := os.Executable(); err == nil {
		exeDir := filepath.Dir(exe)
		candidates = append(candidates,
			filepath.Join(exeDir, "..", "Frameworks", domainLibName),
			filepath.Join(exeDir, "frameworks", domainLibName),
			filepath.Join(exeDir, domainLibName),
		)
	}
	for _, cand := range candidates {
		if abs, err := filepath.Abs(cand); err == nil {
			if _, err := os.Stat(abs); err == nil {
				return abs, nil
			}
		}
	}
	return "", fmt.Errorf("domain bridge library %q not found", domainLibName)
}

// OpenDomainBridge dynamically opens the native CC Switch domain bridge via Zero-Cgo purego.
func OpenDomainBridge(router *ipc.Router, sink EventSink) (*DomainBridge, error) {
	libPath, err := ResolveDomainLibrary()
	if err != nil {
		return nil, err
	}
	libC, err := openLibC(libcLibName)
	if err != nil {
		return nil, fmt.Errorf("load libc %s: %w", libcLibName, err)
	}
	h, err := openDynLib(libPath)
	if err != nil {
		return nil, fmt.Errorf("load domain lib %s: %w", libPath, err)
	}

	b := &DomainBridge{
		handle: h,
		libC:   libC,
		sink:   sink,
		router: router,
	}
	purego.RegisterLibFunc(&b.mallocFn, libC, "malloc")
	purego.RegisterLibFunc(&b.freeFn, libC, "free")
	purego.RegisterLibFunc(&b.setEmitFn, h, "bridge_set_emit_callback")
	purego.RegisterLibFunc(&b.setHostFn, h, "bridge_set_host_callbacks")
	purego.RegisterLibFunc(&b.initFn, h, "bridge_init")
	purego.RegisterLibFunc(&b.invokeWinFn, h, "bridge_invoke_window")
	purego.RegisterLibFunc(&b.deeplinkFn, h, "bridge_handle_deeplink")
	purego.RegisterLibFunc(&b.cmdCountFn, h, "bridge_command_count")
	purego.RegisterLibFunc(&b.listCmdsFn, h, "bridge_list_commands")
	purego.RegisterLibFunc(&b.runMainTaskFn, h, "bridge_run_main_task")
	purego.RegisterLibFunc(&b.trayActionFn, h, "bridge_handle_tray_action")
	purego.RegisterLibFunc(&b.trayClickFn, h, "bridge_handle_tray_icon_click")
	purego.RegisterLibFunc(&b.windowFocusFn, h, "bridge_handle_window_focus")
	purego.RegisterLibFunc(&b.startupStateFn, h, "bridge_get_startup_state")
	purego.RegisterLibFunc(&b.shutdownFn, h, "bridge_shutdown")
	purego.RegisterLibFunc(&b.bridgeFreeFn, h, "bridge_free")

	b.emitCbToken = purego.NewCallback(func(targetPtr, eventPtr, payloadPtr *byte) uintptr {
		target := readCString(targetPtr)
		event := readCString(eventPtr)
		payload := readCString(payloadPtr)
		b.handleEmit(target, event, payload)
		return 0
	})
	b.setEmitFn(b.emitCbToken)

	b.hostFreeCbToken = purego.NewCallback(func(ptr uintptr) uintptr {
		if ptr != 0 {
			b.freeFn(ptr)
		}
		return 0
	})
	b.hostCbToken = purego.NewCallback(func(opPtr, payloadPtr *byte) *byte {
		op := readCString(opPtr)
		payload := readCString(payloadPtr)
		respJSON := b.handleHostOp(op, payload)
		return b.allocCString(respJSON)
	})
	b.setHostFn(b.hostCbToken, b.hostFreeCbToken)

	return b, nil
}

// AttachApp attaches the live Gouri core.App and optional window-state plugin after app creation.
func (b *DomainBridge) AttachApp(app core.App, winState *window_state.Plugin) {
	if b == nil {
		return
	}
	b.mu.Lock()
	b.app = app
	b.winStatePlugin = winState
	b.mu.Unlock()
}

// Init initializes the CC Switch domain state (SQLite DB, migrations, recovery passes, schedulers).
func (b *DomainBridge) Init(cfg core.Config, startupArgs []string) error {
	windows := make([]map[string]any, 0, len(cfg.App.Windows))
	for _, w := range cfg.App.Windows {
		windows = append(windows, map[string]any{
			"label":     w.Label,
			"width":     float64(w.Width),
			"height":    float64(w.Height),
			"minWidth":  float64(w.MinWidth),
			"minHeight": float64(w.MinHeight),
		})
	}
	meta, _ := json.Marshal(map[string]any{
		"identifier":  cfg.Identifier,
		"productName": cfg.ProductName,
		"version":     cfg.Version,
		"args":        startupArgs,
		"app": map[string]any{
			"windows": windows,
		},
	})
	cBuf := cStringBytes(string(meta))
	rc := b.initFn(&cBuf[0])
	runtime.KeepAlive(cBuf)
	if rc != 0 {
		return fmt.Errorf("bridge_init failed with status %d", rc)
	}
	return nil
}

// CommandCount returns the number of domain commands registered in the Rust bridge.
func (b *DomainBridge) CommandCount() int {
	if b == nil || b.cmdCountFn == nil {
		return 0
	}
	return int(b.cmdCountFn())
}

// ListCommands returns all command names registered in the Rust domain bridge.
func (b *DomainBridge) ListCommands() []string {
	if b == nil || b.listCmdsFn == nil {
		return nil
	}
	ptr := b.listCmdsFn()
	if ptr == nil {
		return nil
	}
	raw := readCString(ptr)
	b.bridgeFreeFn(ptr)
	var cmds []string
	_ = json.Unmarshal([]byte(raw), &cmds)
	return cmds
}

// RunMainTask executes a queued Rust main-thread closure identified by taskID.
func (b *DomainBridge) RunMainTask(taskID uint64) bool {
	if b == nil || b.runMainTaskFn == nil {
		return false
	}
	return b.runMainTaskFn(taskID) != 0
}

// HandleTrayAction forwards a tray menu or quick-panel action ID into Rust tray dispatch.
func (b *DomainBridge) HandleTrayAction(eventID string) bool {
	if b == nil || b.trayActionFn == nil {
		return false
	}
	cBuf := cStringBytes(eventID)
	rc := b.trayActionFn(&cBuf[0])
	runtime.KeepAlive(cBuf)
	return rc != 0
}

// HandleTrayIconClick forwards a native tray icon click into Rust tray dispatch.
func (b *DomainBridge) HandleTrayIconClick(button, state string) bool {
	if b == nil || b.trayClickFn == nil {
		return false
	}
	cBtn := cStringBytes(button)
	cSt := cStringBytes(state)
	rc := b.trayClickFn(&cBtn[0], &cSt[0])
	runtime.KeepAlive(cBtn)
	runtime.KeepAlive(cSt)
	return rc != 0
}

// HandleWindowFocus notifies Rust tray_panel about window focus transitions for blur auto-hide.
func (b *DomainBridge) HandleWindowFocus(label string, focused bool) bool {
	if b == nil || b.windowFocusFn == nil {
		return false
	}
	cLabel := cStringBytes(label)
	var f int32
	if focused {
		f = 1
	}
	rc := b.windowFocusFn(&cLabel[0], f)
	runtime.KeepAlive(cLabel)
	return rc != 0
}

// GetStartupState retrieves startup visibility, tray mode, and DB-recovery flags from Rust settings.
func (b *DomainBridge) GetStartupState() StartupState {
	var st StartupState
	if b == nil || b.startupStateFn == nil {
		return st
	}
	ptr := b.startupStateFn()
	if ptr == nil {
		return st
	}
	raw := readCString(ptr)
	b.bridgeFreeFn(ptr)
	_ = json.Unmarshal([]byte(raw), &st)
	return st
}

// HandleDeepLink forwards a ccswitch:// URL into the domain bridge.
func (b *DomainBridge) HandleDeepLink(rawURL string) bool {
	if b == nil || b.deeplinkFn == nil {
		return false
	}
	cBuf := cStringBytes(rawURL)
	rc := b.deeplinkFn(&cBuf[0])
	runtime.KeepAlive(cBuf)
	return rc != 0
}

// Shutdown runs CC Switch's exit cleanup (detach proxy, WAL checkpoint).
func (b *DomainBridge) Shutdown() {
	if b != nil && b.shutdownFn != nil {
		b.shutdownFn()
	}
}

// InvokeWindow dispatches a domain command for the given window label and JSON arguments.
func (b *DomainBridge) InvokeWindow(windowLabel, cmd string, args json.RawMessage) (any, error) {
	if strings.TrimSpace(windowLabel) == "" {
		windowLabel = core.DefaultWindowLabel
	}
	argsStr := "{}"
	if trimmed := strings.TrimSpace(string(args)); trimmed != "" && trimmed != "null" {
		argsStr = trimmed
	}

	cLabel := cStringBytes(windowLabel)
	cCmd := cStringBytes(cmd)
	cArgs := cStringBytes(argsStr)

	ptr := b.invokeWinFn(&cLabel[0], &cCmd[0], &cArgs[0])
	runtime.KeepAlive(cLabel)
	runtime.KeepAlive(cCmd)
	runtime.KeepAlive(cArgs)
	if ptr == nil {
		return nil, fmt.Errorf("bridge_invoke_window(%q) returned null", cmd)
	}
	raw := readCString(ptr)
	b.bridgeFreeFn(ptr)

	var env struct {
		OK    bool            `json:"ok"`
		Data  json.RawMessage `json:"data"`
		Error string          `json:"error"`
	}
	if err := json.Unmarshal([]byte(raw), &env); err != nil {
		return nil, fmt.Errorf("decode bridge response for %q: %w", cmd, err)
	}
	if !env.OK {
		return nil, fmt.Errorf("%s", env.Error)
	}
	if len(env.Data) == 0 || string(env.Data) == "null" {
		return nil, nil
	}
	return env.Data, nil
}

func (b *DomainBridge) handleEmit(target, event, payload string) {
	if b.sink == nil {
		return
	}
	switch event {
	case "__gouri_window_op":
		var op WindowOp
		if json.Unmarshal([]byte(payload), &op) == nil {
			b.sink.HandleWindowOp(op)
		}
		return
	case "__gouri_channel":
		var ch struct {
			ID          uint64          `json:"id"`
			WindowLabel string          `json:"windowLabel"`
			Data        json.RawMessage `json:"data"`
		}
		if json.Unmarshal([]byte(payload), &ch) == nil {
			winLabel := strings.TrimSpace(ch.WindowLabel)
			if winLabel == "" {
				winLabel = strings.TrimSpace(target)
			}
			b.sink.DeliverChannel(winLabel, ch.ID, ch.Data)
		}
		return
	case "__gouri_tray_menu":
		b.sink.HandleTrayMenu(json.RawMessage(payload))
		return
	case "__gouri_tray_submenu_text":
		b.sink.HandleTraySubmenuText(json.RawMessage(payload))
		return
	case "__gouri_tray_icon":
		b.sink.HandleTrayIcon(json.RawMessage(payload))
		return
	case "__gouri_tray_template":
		b.sink.HandleTrayTemplate(json.RawMessage(payload))
		return
	case "__gouri_tray_tooltip":
		b.sink.HandleTrayTooltip(json.RawMessage(payload))
		return
	case "__gouri_tray_left_click":
		b.sink.HandleTrayLeftClick(json.RawMessage(payload))
		return
	}
	var v any
	if payload != "" && payload != "null" {
		_ = json.Unmarshal([]byte(payload), &v)
	}
	b.sink.Emit(target, event, v)
}

func okResp(data any) string {
	raw, _ := json.Marshal(map[string]any{"ok": true, "data": data})
	return string(raw)
}

func errResp(err error) string {
	raw, _ := json.Marshal(map[string]any{"ok": false, "error": err.Error()})
	return string(raw)
}

// handleHostOp routes synchronous OS/shell/window calls from Rust domain commands
// natively through Pure Go Gouri v0.4.0 plugins & runtime controllers.
func (b *DomainBridge) handleHostOp(op, payload string) string {
	ctx := ipc.WithWindowLabel(context.Background(), core.DefaultWindowLabel)
	ctx = ipc.WithOrigin(ctx, "gouri://localhost")
	ctx = ipc.WithPageURL(ctx, "gouri://localhost/")
	var req map[string]any
	_ = json.Unmarshal([]byte(payload), &req)

	invokeRouter := func(cmd string, args any) string {
		if b.router == nil {
			return `{"ok":false,"error":"router unavailable"}`
		}
		rawArgs, _ := json.Marshal(args)
		resp := b.router.Handle(ctx, core.InvokeRequest{
			ID:   "host_" + op,
			Cmd:  cmd,
			Args: rawArgs,
		})
		out, _ := json.Marshal(map[string]any{
			"ok":    resp.OK,
			"data":  resp.Data,
			"error": resp.Error,
		})
		return string(out)
	}

	b.mu.Lock()
	app := b.app
	winState := b.winStatePlugin
	b.mu.Unlock()

	label, _ := req["label"].(string)
	if strings.TrimSpace(label) == "" {
		label = core.DefaultWindowLabel
	}

	switch op {
	case "opener_open_url":
		urlStr, _ := req["url"].(string)
		args := map[string]any{"url": urlStr}
		if w, ok := req["with"].(string); ok && w != "" {
			args["with"] = w
		}
		return invokeRouter("plugin:opener|open_url", args)
	case "opener_open_path":
		p, _ := req["path"].(string)
		args := map[string]any{"path": p}
		if w, ok := req["with"].(string); ok && w != "" {
			args["with"] = w
		}
		return invokeRouter("plugin:opener|open_path", args)
	case "opener_reveal":
		p, _ := req["path"].(string)
		return invokeRouter("plugin:opener|reveal_item_in_dir", map[string]any{"path": p})
	case "dialog_open_file":
		return invokeRouter("plugin:dialog|open", map[string]any{
			"directory":   false,
			"multiple":    false,
			"filters":     req["filters"],
			"defaultPath": req["defaultPath"],
			"title":       req["title"],
		})
	case "dialog_open_folder":
		return invokeRouter("plugin:dialog|open", map[string]any{
			"directory":   true,
			"multiple":    false,
			"defaultPath": req["defaultPath"],
			"title":       req["title"],
		})
	case "dialog_save_file":
		defPath, _ := req["defaultPath"].(string)
		if fileName, _ := req["fileName"].(string); fileName != "" && defPath == "" {
			defPath = fileName
		}
		return invokeRouter("plugin:dialog|save", map[string]any{
			"filters":     req["filters"],
			"defaultPath": defPath,
			"title":       req["title"],
		})
	case "dialog_message":
		return invokeRouter("plugin:dialog|message", map[string]any{
			"message": req["message"],
			"title":   req["title"],
			"kind":    req["kind"],
			"buttons": req["buttons"],
		})
	case "process_exit":
		code := 0
		if f, ok := req["code"].(float64); ok {
			code = int(f)
		}
		return invokeRouter("plugin:process|exit", map[string]any{"code": code})
	case "process_restart":
		return invokeRouter("plugin:process|relaunch", map[string]any{})
	case "updater_check":
		return invokeRouter("plugin:updater|check", map[string]any{})
	case "updater_download":
		ridF, _ := req["rid"].(float64)
		rid := uint64(ridF)
		if rid == 0 {
			return `{"ok":false,"error":"ERR_INVALID_ARGS: updater resource id (rid) must be positive"}`
		}
		args := map[string]any{"rid": rid}
		if onEvent, ok := req["onEvent"]; ok && onEvent != nil {
			args["onEvent"] = onEvent
		}
		return invokeRouter("plugin:updater|download", args)
	case "updater_install":
		ridF, _ := req["rid"].(float64)
		rid := uint64(ridF)
		if rid == 0 {
			return `{"ok":false,"error":"ERR_INVALID_ARGS: updater resource id (rid) must be positive"}`
		}
		return invokeRouter("plugin:updater|install", map[string]any{"rid": rid})
	case "run_on_main_thread":
		tidF, _ := req["taskId"].(float64)
		tid := uint64(tidF)
		if tid > 0 {
			platformDispatchMainAsync(func() {
				_ = b.RunMainTask(tid)
			})
		}
		return okResp(nil)
	case "set_activation_policy":
		policy, _ := req["policy"].(string)
		platformSetActivationPolicy(app, policy, policy == "regular")
		return okResp(nil)
	case "set_dock_visibility":
		vis, _ := req["visible"].(bool)
		policy := "accessory"
		if vis {
			policy = "regular"
		}
		platformSetActivationPolicy(app, policy, vis)
		return okResp(nil)
	case "single_instance_destroy":
		if b.sink != nil {
			b.sink.DestroySingleInstance()
		}
		return okResp(nil)
	case "window_state_save":
		if winState != nil {
			flags := window_state.FlagAll
			if f, ok := req["flags"].(float64); ok && f > 0 {
				flags = window_state.StateFlags(uint32(f))
			}
			if err := winState.SaveWindowState(flags); err != nil {
				return errResp(err)
			}
		}
		return okResp(nil)
	case "window_state_restore":
		if winState != nil {
			flags := window_state.FlagAll
			if f, ok := req["flags"].(float64); ok && f > 0 {
				flags = window_state.StateFlags(uint32(f))
			}
			if err := winState.RestoreState(label, flags); err != nil {
				return errResp(err)
			}
		}
		return okResp(nil)
	case "window_exists":
		if wc, ok := app.(plugin.WindowController); ok {
			return okResp(wc.WindowExists(label))
		}
		return okResp(false)
	case "window_list":
		if wlc, ok := app.(plugin.WindowListController); ok {
			return okResp(wlc.ListWindows())
		}
		return okResp([]string{})
	case "window_create":
		if app == nil {
			return `{"ok":false,"error":"app unavailable"}`
		}
		title, _ := req["title"].(string)
		urlStr, _ := req["url"].(string)
		width := intOrDefault(req["width"], 320)
		height := intOrDefault(req["height"], 420)
		minW := intOrDefault(req["minWidth"], 0)
		minH := intOrDefault(req["minHeight"], 0)
		visible := boolOrDefault(req["visible"], false)
		resizable := boolOrDefault(req["resizable"], false)
		decorations := boolOrDefault(req["decorations"], false)
		transparent := boolOrDefault(req["transparent"], true)
		alwaysOnTop := boolOrDefault(req["alwaysOnTop"], true)
		skipTaskbar := boolOrDefault(req["skipTaskbar"], true)
		shadow := boolOrDefault(req["shadow"], true)
		maximizable := boolOrDefault(req["maximizable"], false)
		minimizable := boolOrDefault(req["minimizable"], false)
		vibrancy, _ := req["vibrancy"].(string)
		_, err := app.CreateWindow(core.WindowOptions{
			Label:       label,
			Title:       title,
			Width:       width,
			Height:      height,
			MinWidth:    minW,
			MinHeight:   minH,
			Resizable:   resizable,
			Visible:     &visible,
			Decorations: &decorations,
			Transparent: transparent,
			AlwaysOnTop: alwaysOnTop,
			SkipTaskbar: skipTaskbar,
			Shadow:      &shadow,
			Maximizable: &maximizable,
			Minimizable: &minimizable,
			Vibrancy:    vibrancy,
			URL:         urlStr,
		})
		if err != nil {
			return errResp(err)
		}
		return okResp(true)
	case "window_show":
		if wc, ok := app.(plugin.WindowController); ok {
			if err := wc.ShowWindow(label); err != nil {
				return errResp(err)
			}
		}
		return okResp(nil)
	case "window_hide":
		if wc, ok := app.(plugin.WindowController); ok {
			if err := wc.HideWindow(label); err != nil {
				return errResp(err)
			}
		}
		return okResp(nil)
	case "window_close":
		if wc, ok := app.(plugin.WindowController); ok {
			if err := wc.CloseWindow(label); err != nil {
				return errResp(err)
			}
		}
		return okResp(nil)
	case "window_destroy":
		if lwc, ok := app.(plugin.WindowLifecycleController); ok {
			if err := lwc.DestroyWindow(label); err != nil {
				return errResp(err)
			}
		} else if wc, ok := app.(plugin.WindowController); ok {
			_ = wc.CloseWindow(label)
		}
		return okResp(nil)
	case "window_set_focus":
		if wfc, ok := app.(plugin.WindowFocusController); ok {
			if err := wfc.FocusWindow(label); err != nil {
				return errResp(err)
			}
		}
		return okResp(nil)
	case "window_unminimize":
		if wsc, ok := app.(plugin.WindowStateController); ok {
			if err := wsc.UnminimizeWindow(label); err != nil {
				return errResp(err)
			}
		}
		return okResp(nil)
	case "window_is_visible":
		if wvc, ok := app.(plugin.WindowVisibilityController); ok {
			v, err := wvc.IsWindowVisible(label)
			if err != nil {
				return errResp(err)
			}
			return okResp(v)
		}
		return okResp(false)
	case "window_is_minimized":
		if wsc, ok := app.(plugin.WindowStateController); ok {
			v, err := wsc.IsWindowMinimized(label)
			if err != nil {
				return errResp(err)
			}
			return okResp(v)
		}
		return okResp(false)
	case "window_is_fullscreen":
		if wsc, ok := app.(plugin.WindowStateController); ok {
			v, err := wsc.IsWindowFullscreen(label)
			if err != nil {
				return errResp(err)
			}
			return okResp(v)
		}
		return okResp(false)
	case "window_set_fullscreen":
		if wsc, ok := app.(plugin.WindowStateController); ok {
			fs, _ := req["fullscreen"].(bool)
			if err := wsc.SetWindowFullscreen(label, fs); err != nil {
				return errResp(err)
			}
		}
		return okResp(nil)
	case "window_set_theme":
		if wtc, ok := app.(plugin.WindowThemeController); ok {
			theme, _ := req["theme"].(string)
			if theme == "system" {
				theme = ""
			}
			if err := wtc.SetWindowTheme(label, theme); err != nil {
				return errResp(err)
			}
		}
		return okResp(nil)
	case "window_set_decorations":
		if wcc, ok := app.(plugin.WindowChromeController); ok {
			dec, _ := req["decorations"].(bool)
			if err := wcc.SetWindowDecorations(label, dec); err != nil {
				return errResp(err)
			}
		}
		return okResp(nil)
	case "window_set_always_on_top":
		if wcc, ok := app.(plugin.WindowChromeController); ok {
			aot, _ := req["alwaysOnTop"].(bool)
			if err := wcc.SetWindowAlwaysOnTop(label, aot); err != nil {
				return errResp(err)
			}
		}
		return okResp(nil)
	case "window_set_skip_taskbar":
		return okResp(nil)
	case "window_set_title":
		if wc, ok := app.(plugin.WindowController); ok {
			title, _ := req["title"].(string)
			if err := wc.SetWindowTitle(label, title); err != nil {
				return errResp(err)
			}
		}
		return okResp(nil)
	case "window_set_size":
		if gc, ok := app.(plugin.WindowGeometryController); ok {
			w, _ := req["width"].(float64)
			h, _ := req["height"].(float64)
			logical := boolOrDefault(req["logical"], true)
			if !logical {
				if mc, ok := app.(plugin.WindowMetricsController); ok {
					if sf, err := mc.WindowScaleFactor(label); err == nil && sf > 0 {
						w /= sf
						h /= sf
					}
				}
			}
			if err := gc.SetWindowSize(label, int(math.Round(w)), int(math.Round(h))); err != nil {
				return errResp(err)
			}
		}
		return okResp(nil)
	case "window_set_position":
		x, _ := req["x"].(float64)
		y, _ := req["y"].(float64)
		logical := boolOrDefault(req["logical"], true)
		if err := platformWindowSetPosition(app, label, x, y, logical); err != nil {
			return errResp(err)
		}
		return okResp(nil)
	case "window_scale_factor":
		if mc, ok := app.(plugin.WindowMetricsController); ok {
			sf, err := mc.WindowScaleFactor(label)
			if err != nil {
				return errResp(err)
			}
			return okResp(sf)
		}
		return okResp(1.0)
	case "window_outer_size":
		if mc, ok := app.(plugin.WindowMetricsController); ok {
			w, h, err := mc.WindowOuterSize(label)
			if err != nil {
				return errResp(err)
			}
			scale := 1.0
			if sf, sErr := mc.WindowScaleFactor(label); sErr == nil && sf > 0 {
				scale = sf
			}
			return okResp(map[string]any{
				"width":  float64(w) * scale,
				"height": float64(h) * scale,
			})
		}
		return `{"ok":false,"error":"metrics controller unavailable"}`
	case "window_outer_position":
		x, y, err := platformWindowOuterPosition(app, label)
		if err != nil {
			return errResp(err)
		}
		return okResp(map[string]any{"x": x, "y": y})
	case "tray_anchor_info":
		return okResp(platformQueryTrayAnchor())
	case "tray_panel_apply":
		platformApplyTrayPanelNative(app, req)
		return okResp(nil)
	default:
		return okResp(nil)
	}
}

func intOrDefault(v any, def int) int {
	if f, ok := v.(float64); ok {
		return int(math.Round(f))
	}
	return def
}

func boolOrDefault(v any, def bool) bool {
	if b, ok := v.(bool); ok {
		return b
	}
	return def
}

func (b *DomainBridge) allocCString(s string) *byte {
	n := len(s) + 1
	ptr := b.mallocFn(uintptr(n))
	if ptr == nil {
		return nil
	}
	dst := unsafe.Slice(ptr, n)
	copy(dst, s)
	dst[len(s)] = 0
	return ptr
}

func cStringBytes(s string) []byte {
	buf := make([]byte, len(s)+1)
	copy(buf, s)
	return buf
}

func readCString(p *byte) string {
	if p == nil {
		return ""
	}
	n := 0
	for *(*byte)(unsafe.Add(unsafe.Pointer(p), n)) != 0 {
		n++
	}
	return string(unsafe.Slice(p, n))
}
