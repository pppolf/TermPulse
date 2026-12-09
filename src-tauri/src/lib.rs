mod commands;
mod mobile_fs;
mod state;

use serde::Serialize;
use tauri::Manager;

use crate::commands::ai::{ai_generate_draft, ai_has_api_key, ai_set_api_key};
use crate::commands::completion::{
    completion_clear_history, completion_delete_history, completion_list_history,
    completion_list_path, completion_query_history, completion_record_history, snippet_delete,
    snippet_list, snippet_upsert,
};
use crate::commands::forward::{
    port_forward_list_active, port_forward_rule_delete, port_forward_rule_list,
    port_forward_rule_upsert, port_forward_start, port_forward_stop,
};
use crate::commands::host::{
    credential_delete, credential_upsert, export_encrypted_bundle, export_session_log, host_delete,
    host_group_delete, host_group_upsert, host_list_tree, host_upsert, import_encrypted_bundle,
    import_ssh_config_preview, import_ssh_hosts_commit, known_hosts_clear, known_hosts_delete,
    known_hosts_list, open_external_url, read_local_key_file, settings_get, settings_set,
    vault_change_passphrase, vault_lock, vault_setup_passphrase, vault_status, vault_unlock,
};
use crate::commands::session::{
    session_ack, session_auth_reply, session_connect, session_disconnect, session_hostkey_decision,
    session_input, session_list_tmux, session_probe, session_resize, session_telemetry,
};
use crate::commands::sftp::{
    sftp_cancel_transfer, sftp_chmod, sftp_default_download_path, sftp_delete,
    sftp_discard_partial, sftp_download, sftp_home_dir, sftp_list_dir, sftp_mkdir,
    sftp_pause_transfer, sftp_read_text_file, sftp_rename, sftp_stat_local_is_dir, sftp_upload,
    sftp_write_text_file,
};
use crate::state::AppState;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthStatus {
    pub app_name: &'static str,
    pub core_version: &'static str,
    pub status: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformInfo {
    pub os: &'static str,
    pub is_mobile: bool,
    pub supports_biometric_plugin: bool,
    pub system_locale: Option<String>,
}

#[tauri::command]
fn ping() -> HealthStatus {
    HealthStatus {
        app_name: "TermPulse",
        core_version: ssh_core::core_version(),
        status: "ok",
    }
}

#[tauri::command]
fn app_platform_info() -> PlatformInfo {
    PlatformInfo {
        os: std::env::consts::OS,
        is_mobile: cfg!(any(target_os = "android", target_os = "ios")),
        supports_biometric_plugin: cfg!(any(target_os = "android", target_os = "ios")),
        system_locale: ssh_core::detect_system_locale(),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_process::init());

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());

    #[cfg(any(target_os = "android", target_os = "ios"))]
    let builder = builder.plugin(tauri_plugin_biometric::init());

    builder
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("termpulse-data"));
            let state = AppState::initialize(&data_dir)
                .map_err(|e| std::io::Error::other(format!("init AppState failed: {e}")))?;
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ping,
            app_platform_info,
            // Host, Group, Credential, Import/Export, Settings
            host_list_tree,
            host_group_upsert,
            host_group_delete,
            host_upsert,
            host_delete,
            credential_upsert,
            credential_delete,
            import_ssh_config_preview,
            import_ssh_hosts_commit,
            export_encrypted_bundle,
            import_encrypted_bundle,
            read_local_key_file,
            export_session_log,
            open_external_url,
            known_hosts_list,
            known_hosts_delete,
            known_hosts_clear,
            vault_status,
            vault_setup_passphrase,
            vault_unlock,
            vault_change_passphrase,
            vault_lock,
            settings_get,
            settings_set,
            // SSH Session
            session_connect,
            session_hostkey_decision,
            session_auth_reply,
            session_input,
            session_resize,
            session_ack,
            session_disconnect,
            session_probe,
            session_telemetry,
            session_list_tmux,
            // Port Forwarding
            port_forward_rule_list,
            port_forward_rule_upsert,
            port_forward_rule_delete,
            port_forward_list_active,
            port_forward_start,
            port_forward_stop,
            // Completion, History, Snippets, AI Draft
            ai_set_api_key,
            ai_has_api_key,
            ai_generate_draft,
            completion_list_path,
            completion_query_history,
            completion_record_history,
            completion_list_history,
            completion_delete_history,
            completion_clear_history,
            snippet_list,
            snippet_upsert,
            snippet_delete,
            // SFTP File Manager
            sftp_home_dir,
            sftp_list_dir,
            sftp_mkdir,
            sftp_rename,
            sftp_chmod,
            sftp_delete,
            sftp_upload,
            sftp_download,
            sftp_default_download_path,
            sftp_stat_local_is_dir,
            sftp_pause_transfer,
            sftp_cancel_transfer,
            sftp_discard_partial,
            sftp_read_text_file,
            sftp_write_text_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
