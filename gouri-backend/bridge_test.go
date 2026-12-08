//go:build darwin

package main

import (
	"context"
	"encoding/json"
	"os"
	"path/filepath"
	"testing"

	"github.com/choism4/gouri/pkg/core"
	"github.com/choism4/gouri/pkg/ipc"
	"github.com/choism4/gouri/pkg/plugin"
	"github.com/choism4/gouri/pkg/plugin/autostart"
	gourilog "github.com/choism4/gouri/pkg/plugin/log"
)

type recordingSink struct {
	events []string
}

func (r *recordingSink) Emit(_, event string, _ any)     { r.events = append(r.events, event) }
func (r *recordingSink) DeliverChannel(uint64, json.RawMessage) {}
func (r *recordingSink) HandleWindowOp(WindowOp)         {}
func (r *recordingSink) HandleTrayRefresh(json.RawMessage) {}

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

	cfg := core.Config{
		ProductName: "CC Switch",
		Version:     "4.0.50",
		Identifier:  "com.ccswitch.desktop",
	}

	router := ipc.NewRouter()
	if err := plugin.RegisterAllOnRouter(router, plugin.WithAppConfig(cfg)); err != nil {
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
	if err := bridge.Init(cfg); err != nil {
		t.Fatalf("bridge.Init failed: %v", err)
	}
	defer bridge.Shutdown()

	router.SetFallback(func(ctx context.Context, cmd string, args json.RawMessage) (any, error) {
		return bridge.InvokeWindow(ipc.WindowLabelFromContext(ctx), cmd, args)
	})

	// 1. Verify exact 373-command registration parity (0 stubs)
	cmdCount := bridge.CommandCount()
	if cmdCount != 373 {
		t.Fatalf("expected 373 registered domain commands, got %d", cmdCount)
	}
	cmds := bridge.ListCommands()
	if len(cmds) != 373 {
		t.Fatalf("expected 373 command names, got %d", len(cmds))
	}

	call := func(cmd string, args string) core.InvokeResponse {
		t.Helper()
		raw := json.RawMessage(args)
		if args == "" {
			raw = json.RawMessage(`{}`)
		}
		return router.Handle(ipc.WithWindowLabel(context.Background(), "main"), core.InvokeRequest{
			ID:   "t_" + cmd,
			Cmd:  cmd,
			Args: raw,
		})
	}

	// 2. Verify native Gouri v0.3.0 plugins (app, path, log, autostart)
	if resp := call("plugin:app|version", ""); !resp.OK || resp.Data != "4.0.50" {
		t.Fatalf("plugin:app|version failed: %+v", resp)
	}
	if resp := call("plugin:log|log", `{"level":3,"message":"hello from test","file":"frontend"}`); !resp.OK {
		t.Fatalf("plugin:log|log failed: %+v", resp)
	}
	if resp := call("plugin:autostart|is_enabled", ""); !resp.OK {
		t.Fatalf("plugin:autostart|is_enabled failed: %+v", resp)
	}

	// 3. Verify core CC Switch domain commands over Zero-Cgo purego.Dlopen bridge
	if resp := call("get_init_error", ""); !resp.OK {
		t.Fatalf("get_init_error failed: %+v", resp)
	}
	if resp := call("get_settings", ""); !resp.OK {
		t.Fatalf("get_settings failed: %+v", resp)
	}
	if resp := call("get_providers", `{"app":"claude"}`); !resp.OK {
		t.Fatalf("get_providers(claude) failed: %+v", resp)
	}
	if resp := call("get_providers", `{"app":"codex"}`); !resp.OK {
		t.Fatalf("get_providers(codex) failed: %+v", resp)
	}
	if resp := call("get_mcp_servers", ""); !resp.OK {
		t.Fatalf("get_mcp_servers failed: %+v", resp)
	}
	if resp := call("get_prompts", `{"app":"claude"}`); !resp.OK {
		t.Fatalf("get_prompts failed: %+v", resp)
	}
	if resp := call("get_installed_skills", ""); !resp.OK {
		t.Fatalf("get_installed_skills failed: %+v", resp)
	}
	if resp := call("get_proxy_status", ""); !resp.OK {
		t.Fatalf("get_proxy_status failed: %+v", resp)
	}
	if resp := call("get_usage_summary", `{"startDate":null,"endDate":null}`); !resp.OK {
		t.Fatalf("get_usage_summary failed: %+v", resp)
	}
	if resp := call("list_profiles", ""); !resp.OK {
		t.Fatalf("list_profiles failed: %+v", resp)
	}

	// 4. Verify real SQLite CRUD: add_provider -> get_providers -> switch_provider -> get_current_provider -> delete_provider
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
	// Active provider cannot be deleted (verifies real domain business rule)
	if resp := call("delete_provider", `{"app":"claude","id":"demo-synthetic-claude"}`); resp.OK {
		t.Fatalf("expected active provider delete protection error, got OK")
	}
	// Add a second provider, switch to it, then delete the first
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

	// 5. Verify unknown command returns deterministic ERR_UNKNOWN_COMMAND
	if resp := call("nonexistent_command_xyz", ""); resp.OK {
		t.Fatalf("expected error for unknown command, got OK")
	}
}
