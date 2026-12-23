package main

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/choism4/gouri/pkg/core"
	"github.com/choism4/gouri/pkg/ipc"
	"github.com/choism4/gouri/pkg/plugin"
	"github.com/choism4/gouri/pkg/plugin/autostart"
	gourilog "github.com/choism4/gouri/pkg/plugin/log"
	"github.com/choism4/gouri/pkg/plugin/updater"
)

type channelDelivery struct {
	targetWindow string
	id           uint64
	data         json.RawMessage
}

type recordingSink struct {
	events     []string
	deliveries []channelDelivery
}

func (r *recordingSink) Emit(_, event string, _ any) { r.events = append(r.events, event) }
func (r *recordingSink) DeliverChannel(targetWindow string, id uint64, data json.RawMessage) {
	r.deliveries = append(r.deliveries, channelDelivery{targetWindow: targetWindow, id: id, data: data})
}
func (r *recordingSink) HandleWindowOp(WindowOp)               {}
func (r *recordingSink) HandleTrayMenu(json.RawMessage)        {}
func (r *recordingSink) HandleTraySubmenuText(json.RawMessage) {}
func (r *recordingSink) HandleTrayIcon(json.RawMessage)        {}
func (r *recordingSink) HandleTrayTemplate(json.RawMessage)    {}
func (r *recordingSink) HandleTrayTooltip(json.RawMessage)     {}
func (r *recordingSink) HandleTrayLeftClick(json.RawMessage)   {}
func (r *recordingSink) DestroySingleInstance()                {}

func trustedCtx(windowLabel string) context.Context {
	ctx := ipc.WithWindowLabel(context.Background(), windowLabel)
	ctx = ipc.WithOrigin(ctx, "gouri://localhost")
	return ipc.WithPageURL(ctx, "gouri://localhost/")
}

func TestSecurityCSPDeliveryAndHashIntegrity(t *testing.T) {
	cfg, err := core.ParseConfig(embeddedConfig)
	if err != nil {
		t.Fatalf("ParseConfig(embeddedConfig): %v", err)
	}
	cfg.Assets = frontendFS()

	csp := strings.TrimSpace(cfg.App.Security.CSP)
	if !strings.Contains(csp, `'sha256-ls27Lc1OytcVawXPVMplz6LyKz2i9KYAVBw3u79qyB4='`) {
		t.Fatalf("CSP missing upstream inline script SHA-256 hash: %q", csp)
	}
	// Verify script-src does NOT allow 'unsafe-inline'
	for _, directive := range strings.Split(csp, ";") {
		d := strings.TrimSpace(directive)
		if strings.HasPrefix(d, "script-src") && strings.Contains(d, "unsafe-inline") {
			t.Fatalf("script-src must not contain unsafe-inline: %q", d)
		}
	}

	assetRouter, err := buildAssetRouter(cfg, false)
	if err != nil {
		t.Fatalf("buildAssetRouter failed: %v", err)
	}

	for _, path := range []string{"gouri://localhost/", "gouri://localhost/index.html", "gouri://localhost/tray-panel.html"} {
		resp := assetRouter.Handle(context.Background(), http.MethodGet, path, nil, nil)
		if resp.StatusCode != http.StatusOK {
			t.Fatalf("GET %s returned status %d, want 200", path, resp.StatusCode)
		}
		gotCSP := resp.Headers["Content-Security-Policy"]
		if gotCSP != csp {
			t.Fatalf("GET %s Content-Security-Policy = %q, want %q", path, gotCSP, csp)
		}
	}
}

func TestCapabilityEnforcementAndScopedDirs(t *testing.T) {
	cleanHome := t.TempDir()
	t.Setenv("HOME", cleanHome)

	cfg, err := core.ParseConfig(embeddedConfig)
	if err != nil {
		t.Fatalf("ParseConfig: %v", err)
	}

	domainCmds := []string{
		"get_settings",
		"get_init_error",
		"get_providers",
		"delete_provider",
		"get_usage_summary",
		"tray_panel_state",
		"tray_panel_action",
	}
	policy, err := buildAppIPCPolicy(domainCmds, false)
	if err != nil {
		t.Fatalf("buildAppIPCPolicy: %v", err)
	}

	router := ipc.NewRouter()
	router.SetPolicy(policy)
	if err := plugin.RegisterAllOnRouter(router,
		plugin.WithAppConfig(cfg),
		plugin.WithAllowedDirs(scopedAllowedDirs()...),
	); err != nil {
		t.Fatalf("RegisterAllOnRouter: %v", err)
	}
	router.SetFallback(func(ctx context.Context, cmd string, _ json.RawMessage) (any, error) {
		return map[string]any{"ok": true, "cmd": cmd, "window": ipc.WindowLabelFromContext(ctx)}, nil
	})

	invokeAs := func(winLabel, origin, pageURL, cmd string, args string) core.InvokeResponse {
		t.Helper()
		ctx := ipc.WithWindowLabel(context.Background(), winLabel)
		ctx = ipc.WithOrigin(ctx, origin)
		ctx = ipc.WithPageURL(ctx, pageURL)
		raw := json.RawMessage(args)
		if args == "" {
			raw = json.RawMessage(`{}`)
		}
		return router.Handle(ctx, core.InvokeRequest{ID: "cap_" + cmd, Cmd: cmd, Args: raw})
	}

	// 1. main window at gouri://localhost can invoke permitted commands & domain APIs
	if resp := invokeAs("main", "gouri://localhost", "gouri://localhost/", "plugin:app|version", ""); !resp.OK {
		t.Fatalf("main plugin:app|version rejected: %+v", resp)
	}
	if resp := invokeAs("main", "gouri://localhost", "gouri://localhost/", "get_settings", ""); !resp.OK {
		t.Fatalf("main get_settings rejected: %+v", resp)
	}

	// 2. main window MUST NOT have plugin:fs or plugin:shell|execute access
	if resp := invokeAs("main", "gouri://localhost", "gouri://localhost/", "plugin:fs|readTextFile", `{"path":"/etc/passwd"}`); resp.OK {
		t.Fatalf("expected plugin:fs|readTextFile to be denied on main, got OK")
	}
	if resp := invokeAs("main", "gouri://localhost", "gouri://localhost/", "plugin:shell|execute", `{"program":"sh"}`); resp.OK {
		t.Fatalf("expected plugin:shell|execute to be denied on main, got OK")
	}

	// 3. tray-panel CAN read state/usage & run tray_panel_action, but is DENIED dangerous plugins & mutations
	if resp := invokeAs("tray-panel", "gouri://localhost", "gouri://localhost/tray-panel.html", "tray_panel_state", ""); !resp.OK {
		t.Fatalf("tray-panel tray_panel_state rejected: %+v", resp)
	}
	if resp := invokeAs("tray-panel", "gouri://localhost", "gouri://localhost/tray-panel.html", "get_usage_summary", ""); !resp.OK {
		t.Fatalf("tray-panel get_usage_summary rejected: %+v", resp)
	}
	for _, deniedCmd := range []string{"plugin:dialog|open", "plugin:updater|check", "plugin:opener|open_url", "plugin:process|exit", "delete_provider"} {
		if resp := invokeAs("tray-panel", "gouri://localhost", "gouri://localhost/tray-panel.html", deniedCmd, ""); resp.OK {
			t.Fatalf("expected %s to be denied on tray-panel, got OK", deniedCmd)
		}
	}

	// 4. Untrusted remote origin on main MUST be denied
	if resp := invokeAs("main", "https://evil.example", "https://evil.example/pwn.html", "get_settings", ""); resp.OK {
		t.Fatalf("expected untrusted origin to be denied on main, got OK")
	}

	// 5. Scoped opener path containment blocks arbitrary system paths
	if resp := invokeAs("main", "gouri://localhost", "gouri://localhost/", "plugin:opener|open_path", `{"path":"/etc/passwd"}`); resp.OK {
		t.Fatalf("expected plugin:opener|open_path(/etc/passwd) to be rejected outside scoped dirs")
	}
}

// This port does not ask the servers of the original project for updates, and its
// page offers none.
func TestNoUpdateCheck(t *testing.T) {
	cfg, err := core.ParseConfig(embeddedConfig)
	if err != nil {
		t.Fatal(err)
	}
	if strings.Contains(string(embeddedConfig), "latest.json") || (cfg.Plugins != nil && cfg.Plugins.Updater != nil) {
		t.Error("the configuration names an update server")
	}
	router := ipc.NewRouter()
	router.SetPolicy(ipc.AllowAll())
	up := updater.New(updater.WithCurrentVersion(cfg.Version))
	if err := up.RegisterOnRouter(router); err != nil {
		t.Fatal(err)
	}
	b := &DomainBridge{router: router, sink: &recordingSink{}}
	if out := b.handleHostOp("updater_check", `{}`); !strings.Contains(out, "no updater endpoints configured") {
		t.Errorf("updater_check: %s", out)
	}
	status, err := noAutoUpdate(context.Background(), nil)
	if err != nil || status.(map[string]any)["supported"] != false {
		t.Errorf("status %v, %v", status, err)
	}
}

func TestUpdaterRIDPropagationRoundTrip(t *testing.T) {
	artifact := []byte("synthetic-cc-switch-update-archive-bytes")
	sum := sha256.Sum256(artifact)
	shaHex := hex.EncodeToString(sum[:])

	var srv *httptest.Server
	srv = httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/latest.json":
			w.Header().Set("Content-Type", "application/json")
			_ = json.NewEncoder(w).Encode(map[string]any{
				"version": "99.0.0",
				"notes":   "Test release",
				"url":     srv.URL + "/cc-switch.tar.gz",
				"sha256":  shaHex,
			})
		case "/cc-switch.tar.gz":
			w.Header().Set("Content-Type", "application/octet-stream")
			_, _ = w.Write(artifact)
		default:
			http.NotFound(w, r)
		}
	}))
	defer srv.Close()

	dlDir := t.TempDir()
	installedPath := ""
	router := ipc.NewRouter()
	up := updater.New(
		updater.WithCurrentVersion("4.0.50"),
		updater.WithEndpoints(srv.URL+"/latest.json"),
		updater.WithDownloadDir(dlDir),
		updater.WithRequireSHA256(true),
		updater.WithoutSignatureVerification(), // the test file has no signature
		updater.WithInstaller(func(_ context.Context, artifactPath string, _ updater.UpdateInfo) error {
			installedPath = artifactPath
			return nil
		}),
	)
	if err := up.RegisterOnRouter(router); err != nil {
		t.Fatalf("updater.RegisterOnRouter: %v", err)
	}

	policy, err := buildAppIPCPolicy(nil, false)
	if err != nil {
		t.Fatal(err)
	}
	router.SetPolicy(policy)

	b := &DomainBridge{router: router, sink: &recordingSink{}}

	// Invalid rid == 0 must be rejected deterministically
	zeroResp := b.handleHostOp("updater_download", `{"rid":0}`)
	var zeroEnv struct {
		OK    bool   `json:"ok"`
		Error string `json:"error"`
	}
	_ = json.Unmarshal([]byte(zeroResp), &zeroEnv)
	if zeroEnv.OK {
		t.Fatalf("expected updater_download(rid=0) to fail, got ok=true")
	}

	// Check via handleHostOp -> preserves positive rid
	chkRaw := b.handleHostOp("updater_check", `{}`)
	var chkEnv struct {
		OK   bool `json:"ok"`
		Data struct {
			RID       uint64 `json:"rid"`
			Available bool   `json:"available"`
			Version   string `json:"version"`
		} `json:"data"`
		Error string `json:"error"`
	}
	if err := json.Unmarshal([]byte(chkRaw), &chkEnv); err != nil || !chkEnv.OK {
		t.Fatalf("updater_check failed: %s (%v)", chkRaw, err)
	}
	if !chkEnv.Data.Available || chkEnv.Data.RID == 0 || chkEnv.Data.Version != "99.0.0" {
		t.Fatalf("unexpected updater_check payload: %+v", chkEnv.Data)
	}

	// Download via handleHostOp passing exact rid
	dlPayload, _ := json.Marshal(map[string]any{"rid": chkEnv.Data.RID})
	dlRaw := b.handleHostOp("updater_download", string(dlPayload))
	var dlEnv struct {
		OK    bool   `json:"ok"`
		Error string `json:"error"`
	}
	_ = json.Unmarshal([]byte(dlRaw), &dlEnv)
	if !dlEnv.OK {
		t.Fatalf("updater_download(rid=%d) failed: %s", chkEnv.Data.RID, dlRaw)
	}

	// Install via handleHostOp passing exact rid
	inRaw := b.handleHostOp("updater_install", string(dlPayload))
	var inEnv struct {
		OK    bool   `json:"ok"`
		Error string `json:"error"`
	}
	_ = json.Unmarshal([]byte(inRaw), &inEnv)
	if !inEnv.OK || installedPath == "" {
		t.Fatalf("updater_install(rid=%d) failed: %s (installedPath=%q)", chkEnv.Data.RID, inRaw, installedPath)
	}
}

func TestChannelTargetedDelivery(t *testing.T) {
	sink := &recordingSink{}
	b := &DomainBridge{sink: sink}
	b.handleEmit("tray-panel", "__gouri_channel", `{"id":77,"windowLabel":"tray-panel","data":{"chunk":1}}`)
	if len(sink.deliveries) != 1 {
		t.Fatalf("expected 1 channel delivery, got %d", len(sink.deliveries))
	}
	if sink.deliveries[0].targetWindow != "tray-panel" || sink.deliveries[0].id != 77 {
		t.Fatalf("unexpected channel delivery: %+v", sink.deliveries[0])
	}
}

func TestDomainBridgeAndGouriPluginsParity(t *testing.T) {
	// Strict privacy & secret isolation: run exclusively in a clean temporary HOME!
	cleanHome := t.TempDir()
	t.Setenv("HOME", cleanHome)

	// Locate built Zero-Tauri cdylib
	libPath, err := filepath.Abs(filepath.Join("frameworks", domainLibName))
	if err != nil {
		t.Fatalf("resolve lib path: %v", err)
	}
	if _, err := os.Stat(libPath); err != nil {
		t.Skipf("domain bridge library not built at %s: %v", libPath, err)
	}
	t.Setenv("GOURI_DOMAIN_LIB", libPath)

	cfg, err := core.ParseConfig(embeddedConfig)
	if err != nil {
		t.Fatalf("ParseConfig: %v", err)
	}

	router := ipc.NewRouter()
	if err := plugin.RegisterAllOnRouter(router,
		plugin.WithAppConfig(cfg),
		plugin.WithAllowedDirs(scopedAllowedDirs()...),
	); err != nil {
		t.Fatalf("RegisterAllOnRouter failed: %v", err)
	}
	logPlugin := gourilog.New(gourilog.WithLevel(gourilog.LevelDebug), gourilog.WithFile(filepath.Join(cleanHome, ".cc-switch", "logs", "test.log"), 1<<20, 1))
	defer func() { _ = logPlugin.Close() }()
	if err := logPlugin.RegisterOnRouter(router); err != nil {
		t.Fatalf("logPlugin.RegisterOnRouter failed: %v", err)
	}
	asPlugin := autostart.New(
		autostart.WithIdentifier(cfg.Identifier),
		autostart.WithAppName(cfg.ProductName),
		autostart.WithDir(filepath.Join(cleanHome, "LaunchAgents")),
	)
	if err := asPlugin.RegisterOnRouter(router); err != nil {
		t.Fatalf("autostart.RegisterOnRouter failed: %v", err)
	}

	sink := &recordingSink{}
	bridge, err := OpenDomainBridge(router, sink)
	if err != nil {
		t.Fatalf("OpenDomainBridge failed: %v", err)
	}

	cmds := bridge.ListCommands()
	if len(cmds) < 350 {
		t.Fatalf("expected >= 350 command names, got %d", len(cmds))
	}
	policy, err := buildAppIPCPolicy(cmds, false)
	if err != nil {
		t.Fatalf("buildAppIPCPolicy failed: %v", err)
	}
	router.SetPolicy(policy)

	if err := bridge.Init(cfg, nil); err != nil {
		t.Fatalf("bridge.Init failed: %v", err)
	}
	defer bridge.Shutdown()

	router.SetFallback(func(ctx context.Context, cmd string, args json.RawMessage) (any, error) {
		return bridge.InvokeWindow(ipc.WindowLabelFromContext(ctx), cmd, args)
	})

	call := func(cmd string, args string) core.InvokeResponse {
		t.Helper()
		raw := json.RawMessage(args)
		if args == "" {
			raw = json.RawMessage(`{}`)
		}
		return router.Handle(trustedCtx("main"), core.InvokeRequest{
			ID:   "t_" + cmd,
			Cmd:  cmd,
			Args: raw,
		})
	}

	// Verify native Gouri v0.4.0 plugins (app, log, autostart) under IPCPolicy
	if resp := call("plugin:app|version", ""); !resp.OK || resp.Data != cfg.Version {
		t.Fatalf("plugin:app|version failed: %+v", resp)
	}
	if resp := call("plugin:log|log", `{"level":3,"message":"hello from test","file":"frontend"}`); !resp.OK {
		t.Fatalf("plugin:log|log failed: %+v", resp)
	}
	if resp := call("plugin:autostart|is_enabled", ""); resp.OK {
		t.Fatalf("expected plugin:autostart|is_enabled to be denied by default capability policy, got OK")
	}

	// Verify core CC Switch domain commands over Zero-Cgo purego bridge
	for _, tc := range []struct {
		cmd  string
		args string
	}{
		{"get_init_error", ""},
		{"get_settings", ""},
		{"get_providers", `{"app":"claude"}`},
		{"get_providers", `{"app":"codex"}`},
		{"get_mcp_servers", ""},
		{"get_prompts", `{"app":"claude"}`},
		{"get_installed_skills", ""},
		{"get_proxy_status", ""},
		{"get_usage_summary", `{"startDate":null,"endDate":null}`},
		{"list_profiles", ""},
	} {
		if resp := call(tc.cmd, tc.args); !resp.OK {
			t.Fatalf("%s failed: %+v", tc.cmd, resp)
		}
	}

	// Verify startup state readback
	st := bridge.GetStartupState()
	if !st.MinimizeToTrayOnClose || !st.ShowInTray {
		t.Logf("startup state: %+v", st)
	}

	// Verify real SQLite CRUD: add_provider -> switch_provider -> get_current_provider -> delete_provider
	addArgs := `{
		"app": "claude",
		"provider": {
			"id": "demo-synthetic-claude",
			"name": "Demo Anthropic Sandbox",
			"settingsConfig": {
				"env": {
					"ANTHROPIC_BASE_URL": "https://api.example.invalid/v1",
					"ANTHROPIC_AUTH_TOKEN": "demo-placeholder-token-0000"
				}
			},
			"category": "custom"
		}
	}`
	if resp := call("add_provider", addArgs); !resp.OK {
		t.Fatalf("add_provider failed: %+v", resp)
	}
	if resp := call("switch_provider", `{"app":"claude","id":"demo-synthetic-claude"}`); !resp.OK {
		t.Fatalf("switch_provider failed: %+v", resp)
	}
	if resp := call("get_current_provider", `{"app":"claude"}`); !resp.OK {
		t.Fatalf("get_current_provider failed: %+v", resp)
	} else {
		var cur string
		rawBytes, _ := json.Marshal(resp.Data)
		_ = json.Unmarshal(rawBytes, &cur)
		if cur != "demo-synthetic-claude" {
			t.Fatalf("expected current provider demo-synthetic-claude, got %q (raw=%s)", cur, string(rawBytes))
		}
	}
	if resp := call("delete_provider", `{"app":"claude","id":"demo-synthetic-claude"}`); resp.OK {
		t.Fatalf("expected active provider delete protection error, got OK")
	}
	addSecond := `{
		"app": "claude",
		"provider": {
			"id": "demo-synthetic-claude-2",
			"name": "Demo Anthropic Secondary",
			"settingsConfig": {
				"env": {
					"ANTHROPIC_BASE_URL": "https://api.example.invalid/v2",
					"ANTHROPIC_AUTH_TOKEN": "demo-placeholder-token-0001"
				}
			},
			"category": "custom"
		}
	}`
	if resp := call("add_provider", addSecond); !resp.OK {
		t.Fatalf("add_provider(2) failed: %+v", resp)
	}
	if resp := call("switch_provider", `{"app":"claude","id":"demo-synthetic-claude-2"}`); !resp.OK {
		t.Fatalf("switch_provider(2) failed: %+v", resp)
	}
	if resp := call("delete_provider", `{"app":"claude","id":"demo-synthetic-claude"}`); !resp.OK {
		t.Fatalf("delete_provider(1) after switching away failed: %+v", resp)
	}
	if resp := call("nonexistent_command_xyz", ""); resp.OK {
		t.Fatalf("expected error for unknown command, got OK")
	}
}

// The Rust domain calls these commands through handleHostOp. The rules of the
// application must allow all of them.
func TestHostCommandsAreAllowed(t *testing.T) {
	policy, err := buildAppIPCPolicy(nil, false)
	if err != nil {
		t.Fatal(err)
	}
	for op, payload := range map[string]string{
		"opener_open_url":    `{"url":"https://example.com"}`,
		"opener_open_path":   `{"path":"/tmp"}`,
		"opener_reveal":      `{"path":"/tmp"}`,
		"dialog_open_file":   `{}`,
		"dialog_open_folder": `{}`,
		"dialog_save_file":   `{}`,
		"dialog_message":     `{"message":"x"}`,
		"process_exit":       `{}`,
		"process_restart":    `{}`,
		"updater_check":      `{}`,
		"updater_download":   `{"rid":1}`,
		"updater_install":    `{"rid":1}`,
	} {
		router := ipc.NewRouter()
		router.SetPolicy(policy)
		router.SetFallback(func(context.Context, string, json.RawMessage) (any, error) { return true, nil })
		b := &DomainBridge{router: router, sink: &recordingSink{}}
		if out := b.handleHostOp(op, payload); !strings.Contains(out, `"ok":true`) {
			t.Errorf("%s: %s", op, out)
		}
	}
}
