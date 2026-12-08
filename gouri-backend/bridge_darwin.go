//go:build darwin

package main

import (
	"context"
	"encoding/json"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
	"sync"
	"unsafe"

	"github.com/choism4/gouri/pkg/core"
	"github.com/choism4/gouri/pkg/ipc"
	"github.com/ebitengine/purego"
)

const domainLibName = "libcc_switch_domain.dylib"

// WindowOp represents a window lifecycle command emitted by the domain bridge.
type WindowOp struct {
	Op          string `json:"op"`
	Label       string `json:"label"`
	Title       string `json:"title,omitempty"`
	Theme       string `json:"theme,omitempty"`
	Decorations *bool  `json:"decorations,omitempty"`
}

// EventSink receives events, channels, tray snapshots, and window ops from the domain bridge.
type EventSink interface {
	Emit(target, event string, payload any)
	DeliverChannel(id uint64, data json.RawMessage)
	HandleWindowOp(op WindowOp)
	HandleTrayRefresh(snapshot json.RawMessage)
}

// DomainBridge loads libcc_switch_domain.dylib strictly without Cgo (CGO_ENABLED=0)
// via ebitengine/purego and dispatches all 373 CC Switch domain commands.
type DomainBridge struct {
	mu              sync.Mutex
	handle          uintptr
	libSystem       uintptr
	mallocFn        func(size uintptr) *byte
	freeFn          func(ptr uintptr)
	setEmitFn       func(cb uintptr)
	setHostFn       func(cb uintptr, freeCb uintptr)
	initFn          func(configJSON *byte) int32
	invokeWinFn     func(label *byte, cmd *byte, argsJSON *byte) *byte
	deeplinkFn      func(url *byte) int32
	cmdCountFn      func() int32
	listCmdsFn      func() *byte
	shutdownFn      func() int32
	bridgeFreeFn    func(ptr *byte)
	emitCbToken     uintptr
	hostCbToken     uintptr
	hostFreeCbToken uintptr

	sink   EventSink
	router *ipc.Router
}

// ResolveDomainLibrary locates libcc_switch_domain.dylib in priority order:
// 1. GOURI_DOMAIN_LIB env var (testing / local override)
// 2. macOS .app bundle Contents/Frameworks/ (via core.ResolveFramework)
// 3. ./frameworks/libcc_switch_domain.dylib next to cwd or executable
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
	}
	if exe, err := os.Executable(); err == nil {
		exeDir := filepath.Dir(exe)
		candidates = append(candidates,
			filepath.Join(exeDir, "..", "Frameworks", domainLibName),
			filepath.Join(exeDir, "frameworks", domainLibName),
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

// OpenDomainBridge dynamically opens libcc_switch_domain.dylib via purego.Dlopen.
func OpenDomainBridge(router *ipc.Router, sink EventSink) (*DomainBridge, error) {
	libPath, err := ResolveDomainLibrary()
	if err != nil {
		return nil, err
	}
	libSys, err := purego.Dlopen("/usr/lib/libSystem.B.dylib", purego.RTLD_NOW|purego.RTLD_GLOBAL)
	if err != nil {
		return nil, fmt.Errorf("dlopen libSystem: %w", err)
	}
	h, err := purego.Dlopen(libPath, purego.RTLD_NOW|purego.RTLD_LOCAL)
	if err != nil {
		return nil, fmt.Errorf("dlopen %s: %w", libPath, err)
	}

	b := &DomainBridge{
		handle:    h,
		libSystem: libSys,
		sink:      sink,
		router:    router,
	}
	purego.RegisterLibFunc(&b.mallocFn, libSys, "malloc")
	purego.RegisterLibFunc(&b.freeFn, libSys, "free")
	purego.RegisterLibFunc(&b.setEmitFn, h, "bridge_set_emit_callback")
	purego.RegisterLibFunc(&b.setHostFn, h, "bridge_set_host_callbacks")
	purego.RegisterLibFunc(&b.initFn, h, "bridge_init")
	purego.RegisterLibFunc(&b.invokeWinFn, h, "bridge_invoke_window")
	purego.RegisterLibFunc(&b.deeplinkFn, h, "bridge_handle_deeplink")
	purego.RegisterLibFunc(&b.cmdCountFn, h, "bridge_command_count")
	purego.RegisterLibFunc(&b.listCmdsFn, h, "bridge_list_commands")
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

// Init initializes the CC Switch domain state (SQLite DB, services, managers).
func (b *DomainBridge) Init(cfg core.Config) error {
	meta, _ := json.Marshal(map[string]any{
		"identifier":  cfg.Identifier,
		"productName": cfg.ProductName,
		"version":     cfg.Version,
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
	return int(b.cmdCountFn())
}

// ListCommands returns all command names registered in the Rust domain bridge.
func (b *DomainBridge) ListCommands() []string {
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

// HandleDeepLink forwards a ccswitch:// URL into the domain bridge.
func (b *DomainBridge) HandleDeepLink(rawURL string) bool {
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
			ID   uint64          `json:"id"`
			Data json.RawMessage `json:"data"`
		}
		if json.Unmarshal([]byte(payload), &ch) == nil {
			b.sink.DeliverChannel(ch.ID, ch.Data)
		}
		return
	case "__gouri_tray_refresh":
		b.sink.HandleTrayRefresh(json.RawMessage(payload))
		return
	}
	var v any
	if payload != "" && payload != "null" {
		_ = json.Unmarshal([]byte(payload), &v)
	}
	b.sink.Emit(target, event, v)
}

// handleHostOp routes synchronous OS/shell calls from Rust domain commands
// natively through Pure Go Gouri v0.3.0 plugins registered on b.router.
func (b *DomainBridge) handleHostOp(op, payload string) string {
	ctx := context.Background()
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

	switch op {
	case "opener_open_url":
		urlStr, _ := req["url"].(string)
		return invokeRouter("plugin:shell|open", map[string]any{"path": urlStr})
	case "opener_open_path":
		p, _ := req["path"].(string)
		return invokeRouter("plugin:shell|open", map[string]any{"path": p})
	case "opener_reveal":
		p, _ := req["path"].(string)
		if p == "" {
			return `{"ok":false,"error":"empty path"}`
		}
		if err := exec.Command("open", "-R", p).Run(); err != nil {
			out, _ := json.Marshal(map[string]any{"ok": false, "error": err.Error()})
			return string(out)
		}
		return `{"ok":true,"data":null}`
	case "dialog_open_file":
		args := map[string]any{
			"directory":   false,
			"multiple":    false,
			"filters":     req["filters"],
			"defaultPath": req["defaultPath"],
			"title":       req["title"],
		}
		return invokeRouter("plugin:dialog|open", args)
	case "dialog_open_folder":
		args := map[string]any{
			"directory":   true,
			"multiple":    false,
			"defaultPath": req["defaultPath"],
			"title":       req["title"],
		}
		return invokeRouter("plugin:dialog|open", args)
	case "dialog_save_file":
		defPath, _ := req["defaultPath"].(string)
		if fileName, _ := req["fileName"].(string); fileName != "" && defPath == "" {
			defPath = fileName
		}
		args := map[string]any{
			"filters":     req["filters"],
			"defaultPath": defPath,
			"title":       req["title"],
		}
		return invokeRouter("plugin:dialog|save", args)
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
		return invokeRouter("plugin:updater|download", map[string]any{})
	case "updater_install":
		return invokeRouter("plugin:updater|install", map[string]any{})
	default:
		return `{"ok":true,"data":null}`
	}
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
