//! Zero-Tauri / Zero-WebView Rung 2 C-ABI domain bridge for CC Switch on Gouri v0.3.0.
//! Compiles upstream `src-tauri/src/` domain services and all 373 commands directly
//! without `tauri`, `wry`, `tao`, `objc2`, or any WebView/GUI crate.
#![allow(dead_code, unused_imports, unused_variables)]

#[path = "../../src-tauri/src/agy_config.rs"]
mod agy_config;
#[path = "../../src-tauri/src/app_config.rs"]
mod app_config;
#[path = "../../src-tauri/src/app_store.rs"]
mod app_store;
#[path = "../../src-tauri/src/app_update.rs"]
mod app_update;
#[path = "../../src-tauri/src/auto_launch.rs"]
mod auto_launch;
#[path = "../../src-tauri/src/claude_desktop_config.rs"]
mod claude_desktop_config;
#[path = "../../src-tauri/src/claude_mcp.rs"]
mod claude_mcp;
#[path = "../../src-tauri/src/claude_plugin.rs"]
mod claude_plugin;
#[path = "../../src-tauri/src/codebuddy_config.rs"]
mod codebuddy_config;
#[path = "../../src-tauri/src/codex_config.rs"]
mod codex_config;
#[path = "../../src-tauri/src/codex_history_migration.rs"]
mod codex_history_migration;
#[path = "../../src-tauri/src/codex_rollout_file.rs"]
mod codex_rollout_file;
#[path = "../../src-tauri/src/codex_state_db.rs"]
mod codex_state_db;
#[path = "../../src-tauri/src/commands/mod.rs"]
mod commands;
#[path = "../../src-tauri/src/config.rs"]
mod config;
#[path = "../../src-tauri/src/copilot_config.rs"]
mod copilot_config;
mod copilot_vscode;
#[path = "../../src-tauri/src/database/mod.rs"]
mod database;
#[path = "../../src-tauri/src/deeplink/mod.rs"]
mod deeplink;
#[path = "../../src-tauri/src/desktop_app.rs"]
mod desktop_app;
#[path = "../../src-tauri/src/dsh_config.rs"]
mod dsh_config;
#[path = "../../src-tauri/src/error.rs"]
mod error;
#[path = "../../src-tauri/src/gemini_config.rs"]
mod gemini_config;
#[path = "../../src-tauri/src/gemini_mcp.rs"]
mod gemini_mcp;
#[path = "../../src-tauri/src/grok_auth.rs"]
mod grok_auth;
#[path = "../../src-tauri/src/grok_config.rs"]
mod grok_config;
#[path = "../../src-tauri/src/hermes_config.rs"]
pub mod hermes_config;
#[path = "../../src-tauri/src/host_open.rs"]
mod host_open;
#[path = "../../src-tauri/src/init_status.rs"]
mod init_status;
#[path = "../../src-tauri/src/jsonc_document.rs"]
mod jsonc_document;
#[path = "../../src-tauri/src/kimi_config.rs"]
mod kimi_config;
#[path = "../../src-tauri/src/kimi_session.rs"]
mod kimi_session;
#[path = "../../src-tauri/src/live/mod.rs"]
pub mod live;
#[path = "../../src-tauri/src/mcode_config.rs"]
mod mcode_config;
#[path = "../../src-tauri/src/mcp/mod.rs"]
mod mcp;
#[path = "../../src-tauri/src/mode/mod.rs"]
pub mod mode;
#[path = "../../src-tauri/src/model_capabilities.rs"]
mod model_capabilities;
#[path = "../../src-tauri/src/omp_config.rs"]
mod omp_config;
#[path = "../../src-tauri/src/openclaw_config.rs"]
mod openclaw_config;
#[path = "../../src-tauri/src/opencode_config.rs"]
mod opencode_config;
#[path = "../../src-tauri/src/panic_hook.rs"]
mod panic_hook;
#[path = "../../src-tauri/src/pi_config/mod.rs"]
mod pi_config;
#[path = "../../src-tauri/src/prompt.rs"]
mod prompt;
#[path = "../../src-tauri/src/prompt_files.rs"]
mod prompt_files;
#[path = "../../src-tauri/src/provider.rs"]
mod provider;
#[path = "../../src-tauri/src/provider_kind.rs"]
mod provider_kind;
#[path = "../../src-tauri/src/proxy/mod.rs"]
mod proxy;
#[path = "../../src-tauri/src/qoder_accounts.rs"]
mod qoder_accounts;
#[path = "../../src-tauri/src/qoder_config.rs"]
pub mod qoder_config;
#[path = "../../src-tauri/src/qoder_models.rs"]
pub mod qoder_models;
#[path = "../../src-tauri/src/services/mod.rs"]
mod services;
#[path = "../../src-tauri/src/session_manager/mod.rs"]
mod session_manager;
#[path = "../../src-tauri/src/settings.rs"]
mod settings;
#[path = "../../src-tauri/src/store.rs"]
mod store;
#[path = "../../src-tauri/src/sync_utils.rs"]
mod sync_utils;
#[path = "../../src-tauri/src/usage_events.rs"]
mod usage_events;
#[path = "../../src-tauri/src/usage_script.rs"]
mod usage_script;
#[path = "../../src-tauri/src/workbuddy_config.rs"]
mod workbuddy_config;
#[path = "../../src-tauri/src/zcode_config.rs"]
mod zcode_config;

#[path = "../../src-tauri/src/tray.rs"]
mod tray;
#[path = "shell_tray_panel.rs"]
mod tray_panel;
#[path = "../../src-tauri/src/lightweight.rs"]
mod lightweight;
#[path = "shell_macos_tray_window.rs"]
mod macos_tray_window;
#[path = "shell_window_fit.rs"]
mod window_fit;

pub use app_config::{AppType, InstalledSkill, McpApps, McpServer, MultiAppConfig, SkillApps};
pub use codex_config::{
    extract_codex_experimental_bearer_token, get_codex_auth_path, get_codex_config_path,
    read_codex_live_settings, write_codex_live_atomic,
};
pub use commands::*;
pub use config::{get_claude_mcp_path, get_claude_settings_path, read_json_file};
pub use database::{Database, Profile};
pub use deeplink::{import_provider_from_deeplink, parse_deeplink_url};
pub use error::AppError;
pub use grok_config::get_grok_config_path;
pub use mcp::{import_from_claude, import_from_codex, sync_single_server_to_codex};
pub use prompt::Prompt;
pub use provider::{Provider, ProviderMeta};
pub use services::{
    profile::{ProfilePayload, ProfileScope, ProfileService, NO_ACTIVE_PROMPT},
    provider::{
        reapply_current_codex_official_live, reapply_current_codex_third_party_live, EditorSave,
    },
    skill::{migrate_skills_to_ssot, ImportSkillSelection},
    ConfigService, McpService, PromptService, ProviderService, SkillService,
};
pub use settings::{update_settings, AppSettings};
pub use store::AppState;

use std::ffi::{c_char, CStr, CString};
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use serde_json::{json, Value};
use tauri::{AppConfig, AppHandle, CommandRegistry, Emitter, Manager, Window};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

static STARTUP_DEEPLINK: AtomicBool = AtomicBool::new(false);

// ============================================================
// Upstream Redaction & Lifecycle Helpers (from src-tauri/src/lib.rs)
// ============================================================

pub(crate) struct RedactedUrl<'a> {
    url: &'a str,
    known_secrets: &'a [String],
}

impl fmt::Display for RedactedUrl<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&redact_url_for_log_with_secrets(
            self.url,
            self.known_secrets,
        ))
    }
}

pub(crate) fn url_for_log(url: &str) -> RedactedUrl<'_> {
    RedactedUrl {
        url,
        known_secrets: &[],
    }
}

pub(crate) fn url_for_log_with_secrets<'a>(
    url: &'a str,
    known_secrets: &'a [String],
) -> RedactedUrl<'a> {
    RedactedUrl { url, known_secrets }
}

const MIN_KNOWN_SECRET_LEN: usize = 8;

pub(crate) fn redact_known_secrets(text: &str, known_secrets: &[String]) -> String {
    redact_known_secrets_with_min_length(text, known_secrets, MIN_KNOWN_SECRET_LEN)
}

pub(crate) fn redact_known_secrets_strict(text: &str, known_secrets: &[String]) -> String {
    redact_known_secrets_with_min_length(text, known_secrets, 1)
}

fn redact_known_secrets_with_min_length(
    text: &str,
    known_secrets: &[String],
    minimum_chars: usize,
) -> String {
    let mut output = text.to_string();
    for secret in known_secrets {
        if secret.chars().count() >= minimum_chars {
            output = output.replace(secret.as_str(), "[REDACTED]");
        }
    }
    output
}

fn strip_bare_userinfo(input: &str) -> &str {
    let authority_end = input.find('/').unwrap_or(input.len());
    match input[..authority_end].rfind('@') {
        Some(at) => &input[at + 1..],
        None => input,
    }
}

pub(crate) fn redact_url_for_log(url_str: &str) -> String {
    redact_url_for_log_with_secrets(url_str, &[])
}

pub(crate) fn redact_url_for_log_with_secrets(url_str: &str, known_secrets: &[String]) -> String {
    let scheme_relative = url_str.starts_with("//");
    let parsed = if scheme_relative {
        url::Url::parse(&format!("https:{url_str}"))
    } else {
        url::Url::parse(url_str)
    };

    let sanitized = match parsed {
        Ok(mut url) if url.has_host() => {
            let _ = url.set_username("");
            let _ = url.set_password(None);
            url.set_query(None);
            url.set_fragment(None);
            let rendered = url.as_str();
            if scheme_relative {
                rendered
                    .strip_prefix("https:")
                    .unwrap_or(rendered)
                    .to_string()
            } else {
                rendered.to_string()
            }
        }
        _ => {
            let without_tail = url_str.split(['?', '#']).next().unwrap_or(url_str);
            strip_bare_userinfo(without_tail).to_string()
        }
    };

    redact_known_secrets(&sanitized, known_secrets)
}

pub(crate) fn redact_url_origin_for_log(url_str: &str) -> String {
    let scheme_relative = url_str.starts_with("//");
    let parsed = if scheme_relative {
        url::Url::parse(&format!("https:{url_str}"))
    } else {
        url::Url::parse(url_str)
    };

    match parsed {
        Ok(url) if url.has_host() => {
            let authority = &url[url::Position::BeforeHost..url::Position::AfterPort];
            if scheme_relative {
                format!("//{authority}")
            } else {
                format!("{}://{authority}", url.scheme())
            }
        }
        _ => "[invalid target]".to_string(),
    }
}

pub(crate) fn error_for_log(error: &str) -> String {
    error
        .lines()
        .filter(|line| {
            !line
                .trim_start()
                .trim_start_matches(|c: char| c.is_ascii_digit())
                .trim_start()
                .starts_with('|')
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn window_state_flags() -> StateFlags {
    let flags = StateFlags::POSITION | StateFlags::MAXIMIZED;
    #[cfg(not(target_os = "linux"))]
    let flags = flags | StateFlags::SIZE;
    flags
}

fn window_state_unreliable(visible: Option<bool>, minimized: Option<bool>) -> bool {
    visible == Some(false) && minimized != Some(true)
}

pub fn save_window_state_before_exit(app_handle: &AppHandle) {
    if let Some(window) = app_handle.get_webview_window("main") {
        if window_state_unreliable(window.is_visible().ok(), window.is_minimized().ok()) {
            log::info!("主窗口处于隐藏状态，跳过保存窗口状态");
            return;
        }
    }
    if let Err(err) = app_handle.save_window_state(window_state_flags()) {
        log::error!("退出前保存窗口状态失败: {err}");
    } else {
        log::info!("已在退出前保存窗口状态");
    }
}

pub fn destroy_single_instance_lock(app_handle: &AppHandle) {
    tauri_plugin_single_instance::destroy(app_handle);
}

pub(crate) fn remove_tray_icon_before_exit(_app_handle: &AppHandle) {}

pub async fn cleanup_before_exit(app_handle: &AppHandle) {
    if let Some(agy) = app_handle.try_state::<commands::AgyAccountState>() {
        agy.0.abandon_pending_logins().await;
    }
    if let Some(state) = app_handle.try_state::<store::AppState>() {
        crate::mode::controller::detach_all(state.inner()).await;
        let _ = tokio::task::spawn_blocking(
            crate::services::provider::claude_direct::finish_tombstones_before_exit,
        )
        .await;
        if let Err(error) = state.db.run_blocking(|db| db.checkpoint_wal()).await {
            log::warn!("WAL checkpoint failed on exit: {error}");
        }
    }
}

pub fn restart_process(app_handle: &AppHandle) -> ! {
    if let Some(state) = app_handle.try_state::<store::AppState>() {
        let _ = state.db.checkpoint_wal();
    }
    destroy_single_instance_lock(app_handle);
    app_handle.restart();
}

#[tauri::command]
async fn update_tray_menu(
    app: tauri::AppHandle,
    _state: tauri::State<'_, AppState>,
) -> Result<bool, String> {
    tray::refresh_tray_menu(&app);
    Ok(true)
}

fn handle_deeplink_url(app: &AppHandle, url_str: &str) -> bool {
    handle_deeplink_url_with_focus(app, url_str, true, "host")
}

fn handle_deeplink_url_with_focus(
    app: &AppHandle,
    url_str: &str,
    focus_main_window: bool,
    source: &str,
) -> bool {
    if !url_str.starts_with("ccswitch://") {
        return false;
    }
    log::info!(
        "✓ Deep link URL detected from {source}: {}",
        url_for_log(url_str)
    );
    let pending = match crate::deeplink::parse_deeplink_url(url_str) {
        Ok(request) => crate::deeplink::PendingDeepLink::Import {
            request: Box::new(request),
        },
        Err(e) => {
            log::error!("✗ Failed to parse deep link URL: {e}");
            crate::deeplink::PendingDeepLink::Error {
                url: url_str.to_string(),
                error: e.to_string(),
            }
        }
    };
    crate::deeplink::set_pending_deeplink(pending);
    let _ = app.emit("deeplink-pending", ());
    if focus_main_window {
        if let Some(win) = app.get_webview_window("main") {
            tray::reveal_main_window(&win, "deeplink");
        }
    }
    true
}

// ============================================================
// Global Bridge State & 373-Command Registry
// ============================================================

struct BridgeContext {
    app: AppHandle,
    registry: CommandRegistry,
}

static BRIDGE: OnceLock<BridgeContext> = OnceLock::new();

fn build_registry() -> CommandRegistry {
    tauri::generate_handler![
            commands::get_providers,
            commands::get_unreadable_providers,
            commands::get_current_provider,
            commands::add_provider,
            commands::update_provider,
            commands::get_provider_editor_view,
            commands::delete_provider,
            commands::add_provider_to_live_config,
            commands::remove_provider_from_live_config,
            commands::switch_provider,
            commands::import_default_config,
            commands::get_claude_desktop_status,
            commands::get_agy_desktop_status,
            commands::get_agy_admin_gateway_path,
            commands::get_claude_desktop_default_routes,
            commands::import_claude_desktop_providers_from_claude,
            commands::ensure_claude_desktop_official_provider,
            commands::ensure_grokbuild_official_provider,
            commands::get_config_status,
            commands::is_desktop_app_installed,
            commands::get_config_dir,
            commands::open_config_folder,
            commands::pick_directory,
            commands::open_external,
            commands::get_init_error,
            commands::get_migration_result,
            commands::get_skills_migration_result,
            commands::open_app_config_folder,
            commands::reveal_app_log_file,
            commands::read_live_provider_settings,
            commands::get_settings,
            commands::save_settings,
            commands::has_codex_unify_history_backup,
            commands::codex_forces_multi_agent_v2,
            commands::get_codex_session_compression,
            commands::set_codex_session_compression,
            commands::get_codex_sessions_disk_usage,
            commands::restore_codex_unified_history,
            commands::get_rectifier_config,
            commands::set_rectifier_config,
            commands::get_optimizer_config,
            commands::set_optimizer_config,
            commands::get_privacy_filter_config,
            commands::set_privacy_filter_config,
            commands::get_log_config,
            commands::set_log_config,
            commands::restart_app,
            commands::install_update_and_restart,
            commands::get_auto_update_status,
            commands::download_app_update,
            commands::check_app_update_available,
            commands::check_for_updates,
            commands::open_portable_update_download,
            commands::is_portable_mode,
            commands::copy_text_to_clipboard,
            commands::list_installed_plugins,
            commands::list_plugin_catalog,
            commands::list_plugin_marketplaces,
            commands::install_plugin,
            commands::uninstall_plugin,
            commands::set_plugin_enabled,
            commands::update_plugin,
            commands::add_plugin_marketplace,
            commands::remove_plugin_marketplace,
            commands::refresh_plugin_marketplaces,
            commands::apply_claude_plugin_config,
            commands::apply_claude_onboarding_skip,
            commands::clear_claude_onboarding_skip,
            // Claude MCP management
            // usage query
            commands::queryProviderUsage,
            commands::testUsageScript,
            // subscription quota
            commands::get_subscription_quota,
            commands::get_codex_oauth_quota,
            commands::get_codex_oauth_models,
            commands::get_xai_oauth_models,
            commands::get_xai_oauth_quota,
            commands::get_coding_plan_quota,
            commands::get_balance,
            // New MCP via config.json (SSOT)
            // Unified MCP management
            commands::get_mcp_servers,
            commands::get_unreadable_mcp_servers,
            commands::start_mcp_connectivity_checks,
            commands::cancel_mcp_connectivity_checks,
            commands::upsert_mcp_server,
            commands::delete_mcp_server,
            commands::toggle_mcp_app,
            commands::import_mcp_from_apps,
            commands::resync_mcp_to_apps,
            // Prompt management
            commands::get_prompts,
            commands::upsert_prompt,
            commands::delete_prompt,
            commands::enable_prompt,
            commands::import_prompt_from_file,
            commands::get_current_prompt_file_content,
            commands::get_prompt_file_location,
            commands::get_pi_prompt_file,
            commands::replace_pi_prompt_file,
            commands::delete_pi_prompt_file,
            commands::list_pi_prompt_templates,
            commands::upsert_pi_prompt_template,
            commands::delete_pi_prompt_template,
            // Pi native provider and session views
            commands::get_pi_current_state,
            commands::set_qoder_default_model,
            commands::get_qoder_auth_status,
            commands::start_qoder_login,
            commands::poll_qoder_login,
            commands::cancel_qoder_login,
            commands::use_qoder_account,
            commands::delete_qoder_account,
            commands::import_current_qoder_account,
            commands::update_pi_provider_usage_script,
            commands::get_pi_session_discovery,
            // Oh My Pi native provider and session views
            commands::get_omp_current_state,
            // Profile management (项目配置方案)
            commands::list_profiles,
            commands::create_profile,
            commands::update_profile,
            commands::delete_profile,
            commands::clear_current_profile,
            commands::apply_profile,
            // Fetch OpenAI-compatible and Anthropic model lists. Response data structure:
            // data[].id, data[]?.owned_by. Special: supports Zhipu OpenAI Responses models[].slug.
            commands::fetch_models_for_config,
            commands::get_agy_models,
            commands::get_opencode_models,
            // ours: endpoint speed test + custom endpoint management
            commands::test_api_endpoints,
            commands::get_custom_endpoints,
            commands::add_custom_endpoint,
            commands::remove_custom_endpoint,
            // app_config_dir override via Store
            commands::get_app_config_dir_override,
            commands::set_app_config_dir_override,
            // provider sort order management
            commands::update_providers_sort_order,
            // theirs: config import/export and dialogs
            commands::export_config_to_file,
            commands::import_config_from_file,
            commands::webdav_test_connection,
            commands::webdav_sync_upload,
            commands::webdav_sync_download,
            commands::webdav_sync_save_settings,
            commands::webdav_sync_clear_settings,
            commands::webdav_sync_fetch_remote_info,
            commands::s3_test_connection,
            commands::s3_sync_upload,
            commands::s3_sync_download,
            commands::s3_sync_save_settings,
            commands::s3_sync_clear_settings,
            commands::s3_sync_fetch_remote_info,
            commands::save_file_dialog,
            commands::open_file_dialog,
            commands::open_zip_file_dialog,
            commands::create_db_backup,
            commands::list_db_backups,
            commands::list_backup_locations,
            commands::delete_backup_location,
            commands::reveal_backup_location,
            commands::restore_db_backup,
            commands::rename_db_backup,
            commands::delete_db_backup,
            commands::sync_current_providers_live,
            // Deep link import
            commands::merge_deeplink_config,
            commands::fetch_deeplink_icon,
            commands::import_from_deeplink_unified,
            commands::peek_pending_deeplink,
            commands::ack_pending_deeplink,
            update_tray_menu,
            // Environment variable management
            commands::check_env_conflicts,
            commands::delete_env_vars,
            // Skill management (v3.10.0+ unified)
            commands::get_installed_skills,
            commands::refresh_local_skill_metadata,
            commands::get_skill_backups,
            commands::delete_skill_backup,
            commands::install_skill_unified,
            commands::uninstall_skill_unified,
            commands::restore_skill_backup,
            commands::toggle_skill_app,
            commands::scan_unmanaged_skills,
            commands::import_skills_from_apps,
            commands::discover_available_skills,
            commands::discover_repo_skills,
            commands::check_skill_updates,
            commands::resync_skills_to_apps,
            commands::update_skill,
            commands::migrate_skill_storage,
            commands::get_cc_switch_skills_dir,
            commands::open_cc_switch_skills_dir,
            commands::open_skill_dir,
            commands::search_skills_sh,
            // Skill management (legacy API compatibility)
            commands::get_skill_repos,
            commands::add_skill_repo,
            commands::remove_skill_repo,
            commands::get_skill_repo_tokens,
            commands::set_skill_repo_token,
            commands::delete_skill_repo_token,
            commands::install_skills_from_zip,
            // Auto launch
            commands::set_auto_launch,
            // Proxy server management
            commands::start_proxy_server,
            commands::stop_proxy_server,
            commands::stop_proxy_with_restore,
            commands::get_proxy_takeover_status,
            commands::set_proxy_takeover_for_app,
            commands::get_app_mode,
            commands::set_proxy_route,
            commands::take_startup_attach_failures,
            tray::take_tray_navigation,
            tray_panel::tray_panel_state,
            tray_panel::tray_panel_placement,
            tray_panel::tray_panel_layout,
            tray_panel::tray_panel_hide,
            tray_panel::tray_panel_action,
            tray::tray_app_page_seen,
            commands::exit_proxy_apps_in_mode,
            commands::get_proxy_status,
            // Global & Per-App Config
            commands::get_global_proxy_config,
            commands::update_global_proxy_config,
            commands::get_proxy_client_host,
            commands::set_proxy_client_host,
            commands::get_proxy_config_for_app,
            commands::update_proxy_config_for_app,
            commands::get_pricing_model_source,
            commands::set_pricing_model_source,
            commands::get_proxy_stack,
            commands::set_proxy_stack_member,
            commands::adopt_codex_stack_catalog,
            commands::restart_codex_app_server_daemon,
            commands::acknowledge_codex_stale_clients,
            // Proxy failover commands
            commands::get_provider_health,
            // Failover queue management
            commands::get_failover_queue,
            commands::add_to_failover_queue,
            commands::remove_from_failover_queue,
            commands::get_auto_failover_enabled,
            commands::set_auto_failover_enabled,
            // Usage statistics
            commands::get_usage_summary,
            commands::get_session_usage_summary,
            commands::get_usage_summary_by_app,
            commands::get_usage_trends,
            commands::get_usage_first_date,
            commands::get_provider_stats,
            commands::get_model_stats,
            commands::get_request_logs,
            commands::get_request_detail,
            commands::get_model_pricing,
            commands::update_model_pricing,
            commands::update_model_pricing_batch,
            commands::delete_model_pricing,
            commands::get_models_dev_sync_config,
            commands::save_models_dev_sync_config,
            commands::record_models_dev_sync_result,
            commands::fetch_models_dev,
            // Session usage sync
            commands::sync_session_usage,
            commands::rebuild_codex_usage,
            commands::get_session_usage_last_sync,
            commands::fetch_exchange_rates,
            // Stream health check
            commands::stream_check_provider,
            // Session manager
            commands::list_sessions,
            commands::sync_session_index,
            commands::search_session_content,
            commands::cancel_session_content_search,
            commands::clear_session_index,
            commands::get_session_messages,
            commands::stream_session_messages,
            commands::get_session_block_content,
            commands::get_session_image,
            commands::reveal_session_path,
            commands::export_session_markdown,
            commands::delete_session,
            commands::delete_sessions,
            commands::launch_session_terminal,
            commands::get_tool_versions,
            commands::run_tool_lifecycle_action,
            commands::prepare_tool_uninstall,
            commands::probe_tool_installations,
            commands::list_tool_installations,
            // Provider terminal
            commands::open_provider_terminal,
            // Universal Provider management
            commands::get_universal_providers,
            commands::upsert_universal_provider,
            commands::delete_universal_provider,
            commands::sync_universal_provider,
            // Custom icon library
            commands::get_custom_icons,
            commands::add_custom_icon,
            commands::rename_custom_icon,
            commands::delete_custom_icon,
            // ZCode specific
            commands::import_zcode_providers_from_live,
            commands::get_zcode_live_provider_ids,
            // OpenCode specific
            commands::import_opencode_providers_from_live,
            commands::get_opencode_live_provider_ids,
            commands::get_opencode_default_model,
            commands::set_opencode_default_model,
            // OpenClaw specific
            commands::import_openclaw_providers_from_live,
            commands::get_openclaw_live_provider_ids,
            commands::get_openclaw_live_provider,
            commands::scan_openclaw_config_health,
            commands::get_openclaw_default_model,
            commands::set_openclaw_default_model,
            commands::get_openclaw_model_catalog,
            commands::set_openclaw_model_catalog,
            commands::get_openclaw_agents_defaults,
            commands::set_openclaw_agents_defaults,
            commands::get_openclaw_env,
            commands::set_openclaw_env,
            commands::get_openclaw_tools,
            commands::set_openclaw_tools,
            // Hermes specific
            commands::import_hermes_providers_from_live,
            commands::get_hermes_live_provider_ids,
            commands::get_hermes_model_config,
            commands::open_hermes_web_ui,
            commands::launch_hermes_dashboard,
            commands::get_hermes_memory,
            commands::set_hermes_memory,
            commands::get_hermes_memory_limits,
            commands::set_hermes_memory_enabled,
            // Global upstream proxy
            commands::get_global_proxy_url,
            commands::set_global_proxy_url,
            commands::test_proxy_url,
            commands::scan_local_proxies,
            commands::diagnose_ip,
            // Window theme control
            commands::set_window_theme,
            // Generic managed auth commands
            commands::auth_start_login,
            commands::auth_poll_for_account,
            commands::auth_cancel_login,
            commands::auth_get_status,
            commands::auth_remove_account,
            commands::auth_set_default_account,
            commands::auth_logout,
            commands::agy_account_quota,
            commands::agy_account_last_quota,
            commands::agy_account_import_current,
            commands::agy_account_open_login_terminal,
            commands::agy_account_open_desktop,
            commands::agy_account_submit_paste,
            commands::workbuddy_account_live_state,
            commands::workbuddy_model_owners,
            commands::workbuddy_account_import_current,
            commands::workbuddy_account_prepare_new_login,
            commands::workbuddy_account_open_app,
            commands::workbuddy_account_quota,
            commands::codebuddy_account_live,
            commands::codebuddy_account_import_current,
            commands::codebuddy_account_open_login_terminal,
            commands::codebuddy_account_quota,
            commands::codebuddy_account_switch_provider,
            commands::claude_account_submit_paste,
            commands::get_claude_account_quota,
            commands::get_claude_default_plan,
            commands::get_claude_login_switch,
            commands::kimi_oauth_status,
            commands::dsh_account_status,
            commands::dsh_account_sign_out,
            commands::dsh_account_login_start,
            commands::dsh_account_login_poll,
            commands::dsh_account_login_cancel,
            commands::kimi_oauth_start,
            commands::kimi_oauth_poll,
            commands::kimi_oauth_cancel,
            commands::kimi_oauth_remove,
            commands::kimi_oauth_quota,
            commands::kimi_oauth_use_account,
            commands::kimi_oauth_models,
            // Copilot OAuth commands (multi-account support)
            commands::copilot_get_models,
            commands::copilot_get_models_for_account,
            commands::copilot_get_usage,
            commands::copilot_get_usage_for_account,
            commands::copilot_cli_signed_in_account,
            // Copilot CLI model sync to VS Code
            commands::get_copilot_vscode_targets,
            commands::get_copilot_vscode_sync_status,
            commands::sync_copilot_vscode,
            // OMO commands
            commands::read_omo_local_file,
            commands::get_current_omo_provider_id,
            commands::disable_current_omo,
            commands::read_omo_slim_local_file,
            commands::get_current_omo_slim_provider_id,
            commands::disable_current_omo_slim,
            // Workspace files (OpenClaw)
            commands::read_workspace_file,
            commands::write_workspace_file,
            // Daily memory files (OpenClaw workspace)
            commands::list_daily_memory_files,
            commands::read_daily_memory_file,
            commands::write_daily_memory_file,
            commands::delete_daily_memory_file,
            commands::search_daily_memory_files,
            commands::open_workspace_directory,
        ]
}

fn initialize_common_config_snippets(state: &store::AppState) {
    for app_type in crate::app_config::AppType::all() {
        if !state
            .db
            .should_auto_extract_config_snippet(&app_type)
            .unwrap_or(false)
        {
            continue;
        }
        if state.proxy_service.live_has_proxy_placeholder(&app_type) {
            continue;
        }

        let settings = match crate::services::provider::ProviderService::read_live_settings(
            app_type.clone(),
        ) {
            Ok(s) => s,
            Err(_) => continue,
        };

        match crate::services::provider::ProviderService::extract_common_config_snippet_from_settings(
            app_type.clone(),
            &settings,
        ) {
            Ok(snippet) if !snippet.is_empty() && snippet != "{}" => {
                match state.db.set_config_snippet(&app_type, Some(snippet)) {
                    Ok(()) => {
                        let _ = state.db.set_config_snippet_cleared(&app_type, false);
                        log::info!(
                            "✓ Auto-extracted common config snippet for {}",
                            app_type.as_str()
                        );
                    }
                    Err(e) => log::warn!(
                        "✗ Failed to save config snippet for {}: {e}",
                        app_type.as_str()
                    ),
                }
            }
            Ok(_) => log::debug!(
                "○ Live config for {} has no extractable common fields",
                app_type.as_str()
            ),
            Err(e) => log::warn!(
                "✗ Failed to extract config snippet for {}: {e}",
                app_type.as_str()
            ),
        }
    }

    let should_run_legacy_migration = state
        .db
        .is_legacy_common_config_migrated()
        .map(|done| !done)
        .unwrap_or(true);

    if should_run_legacy_migration {
        for app_type in [
            crate::app_config::AppType::Claude,
            crate::app_config::AppType::Codex,
            crate::app_config::AppType::Gemini,
        ] {
            if let Err(e) =
                crate::services::provider::ProviderService::migrate_legacy_common_config_usage_if_needed(
                    state,
                    app_type.clone(),
                )
            {
                log::warn!(
                    "✗ Failed to migrate legacy common-config usage for {}: {e}",
                    app_type.as_str()
                );
            }
        }

        if let Err(e) = state.db.set_legacy_common_config_migrated(true) {
            log::warn!("✗ Failed to persist legacy common-config migration flag: {e}");
        }
    }
}

fn is_chinese_locale() -> bool {
    std::env::var("LANG")
        .or_else(|_| std::env::var("LC_ALL"))
        .or_else(|_| std::env::var("LC_MESSAGES"))
        .map(|lang| {
            lang.split(['-', '_', '.', '@'])
                .next()
                .is_some_and(|language| language.eq_ignore_ascii_case("zh"))
        })
        .unwrap_or(false)
}

fn show_migration_error_dialog(app: &AppHandle, error: &str) -> bool {
    let title = if is_chinese_locale() {
        "配置迁移失败"
    } else {
        "Migration Failed"
    };
    let message = if is_chinese_locale() {
        format!(
            "从旧版本迁移配置时发生错误：\n\n{error}\n\n\
            您的数据尚未丢失，旧配置文件仍然保留。\n\
            建议回退到旧版本 CC Switch 以保护数据。"
        )
    } else {
        format!(
            "An error occurred while migrating configuration:\n\n{error}\n\n\
            Your data is NOT lost - the old config file is still preserved."
        )
    };
    let retry_text = if is_chinese_locale() { "重试" } else { "Retry" };
    let exit_text = if is_chinese_locale() { "退出" } else { "Exit" };
    app.dialog()
        .message(&message)
        .title(title)
        .kind(MessageDialogKind::Error)
        .buttons(MessageDialogButtons::OkCancelCustom(
            retry_text.to_string(),
            exit_text.to_string(),
        ))
        .blocking_show()
}

fn show_database_init_error_dialog(
    app: &AppHandle,
    db_path: &std::path::Path,
    error: &str,
) -> bool {
    let title = if is_chinese_locale() {
        "数据库初始化失败"
    } else {
        "Database Initialization Failed"
    };
    let message = if is_chinese_locale() {
        format!(
            "初始化数据库或迁移数据库结构时发生错误：\n\n{error}\n\n\
            数据库文件路径：\n{db}",
            db = db_path.display()
        )
    } else {
        format!(
            "An error occurred while initializing or migrating the database:\n\n{error}\n\n\
            Database file path:\n{db}",
            db = db_path.display()
        )
    };
    let retry_text = if is_chinese_locale() { "重试" } else { "Retry" };
    let exit_text = if is_chinese_locale() { "退出" } else { "Exit" };
    app.dialog()
        .message(&message)
        .title(title)
        .kind(MessageDialogKind::Error)
        .buttons(MessageDialogButtons::OkCancelCustom(
            retry_text.to_string(),
            exit_text.to_string(),
        ))
        .blocking_show()
}

fn init_domain_state(app: &AppHandle, startup_args: &[String]) -> Result<(), String> {
    let _ = rustls::crypto::ring::default_provider().install_default();

    app_store::refresh_app_config_dir_override(app);
    panic_hook::init_app_config_dir(crate::config::get_app_config_dir());
    log::set_max_level(log::LevelFilter::Info);
    usage_events::init(app.clone());

    let app_config_dir = crate::config::get_app_config_dir();
    let db_path = app_config_dir.join("cc-switch.db");
    let json_path = app_config_dir.join("config.json");

    let has_json = json_path.exists();
    let has_db = db_path.exists();

    let migration_config = if !has_db && has_json {
        log::info!("检测到旧版配置文件，验证配置文件...");
        loop {
            match crate::app_config::MultiAppConfig::load() {
                Ok(config) => {
                    log::info!("✓ 配置文件加载成功");
                    break Some(config);
                }
                Err(e) => {
                    log::error!("加载旧配置文件失败: {e}");
                    if !show_migration_error_dialog(app, &e.to_string()) {
                        return Err(format!("Migration cancelled by user: {e}"));
                    }
                }
            }
        }
    } else {
        None
    };

    // 预检：数据库版本过新时，先于任何 schema 写操作进入恢复界面
    match crate::database::Database::stored_user_version_exceeds_supported(&db_path) {
        Ok(Some(version)) => {
            log::warn!("数据库版本过新（v{version}），引导用户在应用内升级应用");
            crate::init_status::set_init_error(crate::init_status::InitErrorPayload {
                path: db_path.display().to_string(),
                error: format!(
                    "数据库版本过新（{version}），当前应用仅支持 {}，请升级应用后再尝试。",
                    crate::database::SCHEMA_VERSION
                ),
                kind: Some("db_version_too_new".to_string()),
                db_version: Some(version),
                supported_version: Some(crate::database::SCHEMA_VERSION),
            });
            if let Some(window) = app.get_webview_window("main") {
                #[cfg(not(target_os = "linux"))]
                crate::window_fit::fit_to_work_area(&window);
                let _ = window.show();
                let _ = window.set_focus();
            }
            return Ok(());
        }
        Ok(None) => {}
        Err(e) => {
            log::warn!("预检数据库版本失败，继续正常初始化流程: {e}");
        }
    }

    let db = loop {
        match crate::database::Database::init() {
            Ok(db) => break Arc::new(db),
            Err(e) => {
                log::error!("Failed to init database: {e}");
                if !show_database_init_error_dialog(app, &db_path, &e.to_string()) {
                    return Err(format!("Failed to init database: {e}"));
                }
            }
        }
    };

    match db.get_log_config() {
        Ok(log_config) => {
            log::set_max_level(log_config.to_level_filter());
        }
        Err(e) => {
            log::set_max_level(log::LevelFilter::Info);
            log::warn!("读取日志配置失败，已回退到 info: {e}");
        }
    }

    if let Some(config) = migration_config {
        log::info!("开始执行数据迁移...");
        match db.migrate_from_json(&config) {
            Ok(_) => {
                log::info!("✓ 配置迁移成功");
                crate::init_status::set_migration_success();
                let archive_path = json_path.with_extension("json.migrated");
                if let Err(e) = std::fs::rename(&json_path, &archive_path) {
                    log::warn!("归档旧配置文件失败: {e}");
                }
            }
            Err(e) => {
                log::error!("配置迁移失败: {e}，将从现有配置导入");
            }
        }
    }

    let app_state = AppState::new(db);
    app_state.proxy_service.set_app_handle(app.clone());

    crate::mode::operation::recover_on_startup(&app_state.db);
    crate::services::provider::claude_direct::resume_tombstone_sweep();

    let _ = app_state.db.init_default_skill_repos();

    match app_state.db.get_setting("skills_ssot_migration_pending") {
        Ok(Some(flag)) if flag == "true" || flag == "1" => {
            let has_existing = app_state
                .db
                .get_all_installed_skills()
                .map(|skills| !skills.is_empty())
                .unwrap_or(false);
            if has_existing {
                let _ = app_state
                    .db
                    .set_setting("skills_ssot_migration_pending", "false");
            } else {
                match crate::services::skill::migrate_skills_to_ssot(&app_state.db) {
                    Ok(count) => {
                        if count > 0 {
                            crate::init_status::set_skills_migration_result(count);
                        }
                        let _ = app_state
                            .db
                            .set_setting("skills_ssot_migration_pending", "false");
                    }
                    Err(e) => {
                        log::warn!("✗ Failed to auto import legacy skills to SSOT: {e}");
                        crate::init_status::set_skills_migration_error(e.to_string());
                    }
                }
            }
        }
        Ok(_) => {}
        Err(e) => log::warn!("✗ Failed to read skills migration flag: {e}"),
    }

    let first_run_already_confirmed = crate::settings::get_settings()
        .first_run_notice_confirmed
        .unwrap_or(false);
    let fresh_install_at_startup = app_state.db.is_providers_empty().unwrap_or(false);

    for app_type in
        crate::app_config::AppType::all().filter(crate::services::provider::imports_default_config)
    {
        if !crate::services::provider::should_import_default_config_on_startup(
            &app_state,
            &app_type,
        )
        .unwrap_or(false)
        {
            continue;
        }
        let _ = ProviderService::import_default_config(&app_state, app_type.clone());
    }

    if let Err(error) = crate::services::provider::initialize_dsh_profiles(&app_state) {
        log::warn!("Initializing DeepSeek Harness profiles failed: {error}");
    }

    if let Err(e) = app_state.db.init_default_official_providers() {
        log::warn!("✗ Failed to seed official providers: {e}");
    }

    {
        let db_for_codex_history_migration = app_state.db.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let _ = crate::codex_history_migration::maybe_migrate_codex_third_party_history_provider_bucket(
                &db_for_codex_history_migration,
            );
            let _ = crate::codex_history_migration::maybe_migrate_codex_provider_template_bucket(
                &db_for_codex_history_migration,
            );
            let _ = crate::codex_history_migration::maybe_migrate_codex_legacy_official_history_to_openai_bucket();
            let _ = crate::codex_history_migration::maybe_migrate_codex_official_history_to_unified_bucket();
        });
    }

    if !first_run_already_confirmed && fresh_install_at_startup {
        log::info!("✓ First-run welcome notice pending");
    }

    let _ = crate::services::provider::import_opencode_providers_from_live(&app_state);
    let _ = crate::services::provider::import_openclaw_providers_from_live(&app_state);
    let _ = crate::services::provider::import_hermes_providers_from_live(&app_state);
    let _ = crate::services::provider::import_pi_providers_from_live(&app_state);
    let _ = crate::services::provider::import_omp_providers_from_live(&app_state);
    let _ = crate::services::provider::import_zcode_providers_from_live(&app_state);

    {
        let has_omo = app_state
            .db
            .get_all_providers(&AppType::OpenCode)
            .map(|providers| providers.values().any(|p| p.category.as_deref() == Some("omo")))
            .unwrap_or(true);
        if !has_omo {
            let _ = crate::services::OmoService::import_from_local(
                &app_state,
                &crate::services::omo::STANDARD,
            );
        }
    }
    {
        let has_omo_slim = app_state
            .db
            .get_all_providers(&AppType::OpenCode)
            .map(|providers| {
                providers
                    .values()
                    .any(|p| p.category.as_deref() == Some("omo-slim"))
            })
            .unwrap_or(true);
        if !has_omo_slim {
            let _ = crate::services::OmoService::import_from_local(
                &app_state,
                &crate::services::omo::SLIM,
            );
        }
    }

    if app_state.db.is_mcp_table_empty().unwrap_or(false) {
        for app_type in [
            AppType::Claude,
            AppType::Codex,
            AppType::Gemini,
            AppType::GrokBuild,
            AppType::OpenCode,
            AppType::Hermes,
        ] {
            let _ = crate::services::mcp::McpService::import_from_app(&app_state, &app_type);
        }
    }

    if app_state.db.is_prompts_table_empty().unwrap_or(false) {
        for app_type in [
            AppType::Claude,
            AppType::Codex,
            AppType::Gemini,
            AppType::GrokBuild,
            AppType::OpenCode,
            AppType::OpenClaw,
            AppType::Hermes,
            AppType::Pi,
            AppType::Mcode,
            AppType::WorkBuddy,
            AppType::Codebuddy,
        ] {
            let _ = crate::services::prompt::PromptService::import_from_file_on_first_launch(
                &app_state,
                app_type,
            );
        }
    }

    if let Err(e) = app_store::migrate_app_config_dir_from_settings(app) {
        log::warn!("迁移 app_config_dir 失败: {e}");
    }

    let mut startup_deeplink = false;
    for arg in startup_args {
        if handle_deeplink_url_with_focus(app, arg, false, "startup args") {
            startup_deeplink = true;
            break;
        }
    }
    STARTUP_DEEPLINK.store(startup_deeplink, Ordering::Release);

    crate::services::auto_sync::start_worker::<crate::services::webdav_auto_sync::WebDavAutoSync>(
        app_state.db.clone(),
        app.clone(),
    );
    crate::services::auto_sync::start_worker::<crate::services::s3_auto_sync::S3AutoSync>(
        app_state.db.clone(),
        app.clone(),
    );

    let data_dir = crate::config::get_app_config_dir();
    let copilot_auth_manager =
        crate::proxy::providers::copilot_auth::CopilotAuthManager::new(data_dir.clone());
    let codex_oauth_manager = app_state.codex_oauth_manager.clone();
    let xai_oauth_manager = app_state.xai_oauth_manager.clone();
    let agy_manager = crate::services::agy_account::AgyAccountManager::new(data_dir.clone());
    let workbuddy_manager =
        crate::services::workbuddy_account::WorkBuddyAccountManager::new(data_dir.clone());
    let codebuddy_manager = Arc::new(
        crate::services::codebuddy_account::CodebuddyAccountManager::new(data_dir.clone()),
    );
    let claude_manager =
        crate::services::claude_account::ClaudeAccountManager::new(data_dir.clone());

    let proxy_url = app_state.db.get_global_proxy_url().ok().flatten();
    if let Err(e) = crate::proxy::http_client::init(proxy_url.as_deref()) {
        log::error!("[GlobalProxy] Failed to initialize with saved config: {e}");
        if proxy_url.is_some() {
            let _ = app_state.db.set_global_proxy_url(None);
        }
        let _ = crate::proxy::http_client::init(None);
    }

    let db_for_claude_recover = app_state.db.clone();
    let data_dir_for_claude = data_dir.clone();
    let codebuddy_for_recover = codebuddy_manager.clone();

    app.manage(app_state);
    app.manage(services::kimi_oauth::KimiOAuthManager::default());
    app.manage(commands::QoderAuthState::default());
    app.manage(commands::skill::SkillServiceState(Arc::new(SkillService::new())));
    app.manage(commands::CopilotAuthState(Arc::new(
        tokio::sync::RwLock::new(copilot_auth_manager),
    )));
    app.manage(commands::CodexOAuthState(codex_oauth_manager));
    app.manage(commands::XaiOAuthState(xai_oauth_manager));
    app.manage(commands::AgyAccountState(Arc::new(agy_manager)));
    app.manage(commands::WorkBuddyAccountState(Arc::new(workbuddy_manager)));
    app.manage(commands::CodebuddyAccountState(codebuddy_manager));
    app.manage(commands::ClaudeAccountState(Arc::new(claude_manager)));

    tauri::async_runtime::spawn(async move {
        match codebuddy_for_recover.recover_stale_marker().await {
            Ok(true) => log::info!("[CodebuddyAccount] 已恢复上次未完成登录前的登录"),
            Ok(false) => {}
            Err(error) => log::warn!("[CodebuddyAccount] 恢复登出标记失败: {error}"),
        }
    });

    std::thread::spawn(move || {
        crate::services::provider::claude_official::recover_login_switch(&db_for_claude_recover);
        crate::services::claude_account::sync_all_shared(&data_dir_for_claude)
    });

    crate::app_update::spawn_background_loop(app.clone());

    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app_handle.state::<AppState>();

        if let Err(e) =
            crate::services::provider::ProviderService::scrub_leaked_gemini_common_config(&state)
                .await
        {
            log::warn!("清理 Gemini 通用配置泄漏凭据失败: {e}");
        }

        initialize_common_config_snippets(&state);

        crate::mode::controller::startup(&state).await;

        if let Err(e) = crate::services::provider::agy_direct::migrate_legacy_launcher(&state.db) {
            log::warn!("清理旧版 agy 启动器失败: {e}");
        }

        crate::tray::mark_startup_settled(&app_handle);

        crate::services::provider::codex_official_models::start_background_checks(
            state.inner().clone(),
        );

        let db_for_timer = state.db.clone();
        tauri::async_runtime::spawn(async move {
            const PERIODIC_MAINTENANCE_INTERVAL_SECS: u64 = 24 * 60 * 60;
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(
                PERIODIC_MAINTENANCE_INTERVAL_SECS,
            ));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                interval.tick().await;
                let db = db_for_timer.clone();
                match tauri::async_runtime::spawn_blocking(move || db.periodic_backup_if_needed())
                    .await
                {
                    Ok(Ok(())) => {}
                    Ok(Err(e)) => log::warn!("Periodic maintenance failed: {e}"),
                    Err(e) => log::warn!("Periodic maintenance task failed: {e}"),
                }
            }
        });

        let db_for_session_sync = state.db.clone();
        tauri::async_runtime::spawn(async move {
            const SESSION_SYNC_INTERVAL_SECS: u64 = 10 * 60;

            async fn run_session_sync(
                db: std::sync::Arc<crate::database::Database>,
                backfill: bool,
            ) {
                if !backfill && !crate::settings::get_settings().session_auto_sync_enabled {
                    return;
                }
                let _guard = crate::services::session_usage::session_sync_mutex()
                    .lock()
                    .await;
                let task = tauri::async_runtime::spawn_blocking(move || {
                    if backfill {
                        if let Err(error) = db.backfill_missing_usage_costs() {
                            log::warn!("Usage cost startup backfill failed: {error}");
                        }
                    }
                    if !crate::settings::get_settings().session_auto_sync_enabled {
                        return crate::services::session_usage::SessionSyncResult::default();
                    }
                    crate::services::session_usage::sync_all_unlocked(&db)
                });
                match task.await {
                    Ok(result) if !result.errors.is_empty() => {
                        log::warn!(
                            "Session usage sync completed with {} error(s)",
                            result.errors.len()
                        );
                    }
                    Ok(_) => {}
                    Err(error) => log::warn!("Session usage blocking task failed: {error}"),
                }
            }

            run_session_sync(db_for_session_sync.clone(), true).await;

            let mut interval = tokio::time::interval(std::time::Duration::from_secs(
                SESSION_SYNC_INTERVAL_SECS,
            ));
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            interval.tick().await;
            loop {
                interval.tick().await;
                run_session_sync(db_for_session_sync.clone(), false).await;
            }
        });
    });

    let settings = crate::settings::get_settings();
    if settings.lightweight_mode && !startup_deeplink {
        if let Err(e) = crate::lightweight::enter_lightweight_mode(app) {
            log::error!("启动时恢复轻量模式失败: {e}");
        }
    }

    Ok(())
}

// ============================================================
// C-ABI Exports (loaded via Pure Go purego.Dlopen, CGO_ENABLED=0)
// ============================================================

fn to_c_string(s: String) -> *mut c_char {
    match CString::new(s) {
        Ok(cs) => cs.into_raw(),
        Err(_) => CString::new(r#"{"ok":false,"error":"interior NUL in response"}"#)
            .unwrap()
            .into_raw(),
    }
}

#[no_mangle]
pub extern "C" fn bridge_set_emit_callback(cb: Option<tauri::EmitCallback>) {
    tauri::set_emit_callback(cb);
}

#[no_mangle]
pub extern "C" fn bridge_set_host_callbacks(
    cb: Option<tauri::HostCallback>,
    free_cb: Option<tauri::HostFreeCallback>,
) {
    tauri::set_host_callbacks(cb, free_cb);
}

#[no_mangle]
pub extern "C" fn bridge_init(config_json: *const c_char) -> i32 {
    if BRIDGE.get().is_some() {
        return 0;
    }
    let mut cfg = AppConfig::default();
    let mut startup_args: Vec<String> = Vec::new();
    if !config_json.is_null() {
        if let Ok(s) = unsafe { CStr::from_ptr(config_json) }.to_str() {
            if let Ok(v) = serde_json::from_str::<Value>(s) {
                if let Some(id) = v.get("identifier").and_then(|x| x.as_str()) {
                    if !id.is_empty() {
                        cfg.identifier = id.to_string();
                    }
                }
                if let Some(name) = v.get("productName").and_then(|x| x.as_str()) {
                    cfg.product_name = Some(name.to_string());
                }
                if let Some(ver) = v.get("version").and_then(|x| x.as_str()) {
                    cfg.version = Some(ver.to_string());
                }
                if let Some(arr) = v.get("args").and_then(|x| x.as_array()) {
                    for item in arr {
                        if let Some(a) = item.as_str() {
                            startup_args.push(a.to_string());
                        }
                    }
                }
            }
        }
    }

    // Ensure Tokio runtime is ready before domain setup
    let _ = tauri::async_runtime::runtime();
    let app = AppHandle::new(cfg);
    if let Err(err) = init_domain_state(&app, &startup_args) {
        eprintln!("[cc_switch_domain] bridge_init error: {err}");
        return -1;
    }
    let registry = build_registry();
    let _ = BRIDGE.set(BridgeContext { app, registry });
    0
}

#[no_mangle]
pub extern "C" fn bridge_command_count() -> i32 {
    BRIDGE
        .get()
        .map(|b| b.registry.list_commands().len() as i32)
        .unwrap_or_else(|| build_registry().list_commands().len() as i32)
}

#[no_mangle]
pub extern "C" fn bridge_list_commands() -> *mut c_char {
    let list = BRIDGE
        .get()
        .map(|b| b.registry.list_commands())
        .unwrap_or_else(|| build_registry().list_commands());
    let json_str = serde_json::to_string(list).unwrap_or_else(|_| "[]".to_string());
    to_c_string(json_str)
}

#[no_mangle]
pub extern "C" fn bridge_handle_deeplink(url_ptr: *const c_char) -> i32 {
    let Some(ctx) = BRIDGE.get() else {
        return 0;
    };
    if url_ptr.is_null() {
        return 0;
    }
    let Ok(url_str) = unsafe { CStr::from_ptr(url_ptr) }.to_str() else {
        return 0;
    };
    if handle_deeplink_url(&ctx.app, url_str) { 1 } else { 0 }
}

#[no_mangle]
pub extern "C" fn bridge_invoke_window(
    window_label: *const c_char,
    cmd: *const c_char,
    args_json: *const c_char,
) -> *mut c_char {
    let Some(ctx) = BRIDGE.get() else {
        return to_c_string(json!({"ok": false, "error": "bridge not initialized"}).to_string());
    };
    let label = if window_label.is_null() {
        "main"
    } else {
        unsafe { CStr::from_ptr(window_label) }.to_str().unwrap_or("main")
    };
    let cmd_str = if cmd.is_null() {
        ""
    } else {
        unsafe { CStr::from_ptr(cmd) }.to_str().unwrap_or("")
    };
    let args_val: Value = if args_json.is_null() {
        Value::Object(Default::default())
    } else {
        let raw = unsafe { CStr::from_ptr(args_json) }.to_str().unwrap_or("{}");
        if raw.trim().is_empty() || raw.trim() == "null" {
            Value::Object(Default::default())
        } else {
            serde_json::from_str(raw).unwrap_or_else(|_| Value::Object(Default::default()))
        }
    };

    let win = Window::new(label, ctx.app.clone());
    let Some(fut) = ctx.registry.dispatch(ctx.app.clone(), win, cmd_str, args_val) else {
        return to_c_string(
            json!({"ok": false, "error": format!("ERR_UNKNOWN_COMMAND: unknown command {cmd_str:?}")})
                .to_string(),
        );
    };

    let result = tauri::async_runtime::block_on(fut);
    let payload = match result {
        Ok(data) => json!({"ok": true, "data": data}),
        Err(err) => json!({"ok": false, "error": err}),
    };
    to_c_string(payload.to_string())
}

#[no_mangle]
pub extern "C" fn bridge_run_main_task(task_id: u64) -> i32 {
    if tauri::execute_main_task(task_id) {
        1
    } else {
        0
    }
}

#[no_mangle]
pub extern "C" fn bridge_handle_tray_action(event_id_ptr: *const c_char) -> i32 {
    let Some(ctx) = BRIDGE.get() else {
        return 0;
    };
    if event_id_ptr.is_null() {
        return 0;
    }
    let Ok(event_id) = unsafe { CStr::from_ptr(event_id_ptr) }.to_str() else {
        return 0;
    };
    tray::handle_tray_menu_event(&ctx.app, event_id);
    1
}

#[no_mangle]
pub extern "C" fn bridge_handle_tray_icon_click(
    button_ptr: *const c_char,
    state_ptr: *const c_char,
) -> i32 {
    let Some(ctx) = BRIDGE.get() else {
        return 0;
    };
    let button_str = if button_ptr.is_null() {
        "Left"
    } else {
        unsafe { CStr::from_ptr(button_ptr) }
            .to_str()
            .unwrap_or("Left")
    };
    let state_str = if state_ptr.is_null() {
        "Up"
    } else {
        unsafe { CStr::from_ptr(state_ptr) }
            .to_str()
            .unwrap_or("Up")
    };
    let button = match button_str {
        "Right" => tauri::tray::MouseButton::Right,
        "Middle" => tauri::tray::MouseButton::Middle,
        _ => tauri::tray::MouseButton::Left,
    };
    let button_state = match state_str {
        "Down" => tauri::tray::MouseButtonState::Down,
        _ => tauri::tray::MouseButtonState::Up,
    };
    let tray_icon = tauri::tray::TrayIcon {
        id: tray::TRAY_ID.to_string(),
        app: ctx.app.clone(),
    };
    tray::handle_tray_icon_event(
        &tray_icon,
        tauri::tray::TrayIconEvent::Click {
            button,
            button_state,
            rect: tauri::Rect::default(),
        },
    );
    1
}

#[no_mangle]
pub extern "C" fn bridge_handle_window_focus(label_ptr: *const c_char, focused: i32) -> i32 {
    let Some(ctx) = BRIDGE.get() else {
        return 0;
    };
    if label_ptr.is_null() {
        return 0;
    }
    let Ok(label) = unsafe { CStr::from_ptr(label_ptr) }.to_str() else {
        return 0;
    };
    tray_panel::handle_focus_change(&ctx.app, label, focused != 0);
    1
}

#[no_mangle]
pub extern "C" fn bridge_get_startup_state() -> *mut c_char {
    let settings = crate::settings::get_settings();
    let in_db_recovery = crate::init_status::get_init_error()
        .map(|p| p.kind.as_deref() == Some("db_version_too_new"))
        .unwrap_or(false);
    let payload = json!({
        "silentStartup": settings.silent_startup,
        "lightweightMode": settings.lightweight_mode,
        "minimizeToTrayOnClose": settings.minimize_to_tray_on_close,
        "nativeTrayMenu": settings.native_tray_menu,
        "usesNativeMenu": tray_panel::uses_native_menu(),
        "showInTray": settings.show_in_tray,
        "dbVersionTooNew": in_db_recovery,
        "startupDeeplink": STARTUP_DEEPLINK.load(Ordering::Acquire),
    });
    to_c_string(payload.to_string())
}

#[no_mangle]
pub extern "C" fn bridge_shutdown() -> i32 {
    if let Some(ctx) = BRIDGE.get() {
        tauri::async_runtime::block_on(cleanup_before_exit(&ctx.app));
    }
    0
}

#[no_mangle]
pub extern "C" fn bridge_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe {
            let _ = CString::from_raw(ptr);
        }
    }
}
