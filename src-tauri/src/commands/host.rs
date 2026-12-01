use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use ssh_core::config_import::{parse_ssh_config_file, ImportedSshHost};
use ssh_core::crypto::EncryptedEnvelope;
use ssh_core::db::{
    normalize_env_color, sanitize_startup_command, CredentialMeta, ExportedCredentialSecret,
    HostConfig, HostGroup, HostTreeSnapshot, KnownHostEntry,
};
use ssh_core::error::{CoreError, ErrorPayload};
use ssh_core::secret::{SecretStore, VaultStatus};
use ssh_core::ssh::ProxyConfig;
use tauri::{AppHandle, State};
use uuid::Uuid;

use crate::mobile_fs;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupUpsertRequest {
    pub id: Option<String>,
    pub parent_id: Option<String>,
    pub name: String,
    pub sort_order: Option<i32>,
}

fn deserialize_optional_nullable<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostUpsertRequest {
    pub id: Option<String>,
    pub group_id: Option<String>,
    pub name: String,
    pub hostname: String,
    pub port: u16,
    pub username: String,
    pub credential_id: Option<String>,
    pub jump_host_id: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_nullable")]
    pub proxy_json: Option<Option<String>>,
    pub proxy_password: Option<String>,
    pub clear_proxy_password: Option<bool>,
    pub keepalive_sec: Option<u32>,
    pub history_enabled: Option<bool>,
    pub tags: Option<Vec<String>>,
    pub notes: Option<String>,
    pub startup_command: Option<String>,
    pub env_color: Option<String>,
    pub auto_reconnect: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialUpsertRequest {
    pub id: Option<String>,
    pub name: String,
    pub auth_type: String,
    pub secret_value: Option<String>,
    pub passphrase: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BundleImportSummary {
    pub groups_imported: usize,
    pub credentials_imported: usize,
    pub hosts_imported: usize,
    pub snippets_imported: usize,
}

#[tauri::command]
pub fn host_list_tree(state: State<'_, AppState>) -> Result<HostTreeSnapshot, ErrorPayload> {
    state.db.load_host_tree().map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub fn host_group_upsert(
    request: GroupUpsertRequest,
    state: State<'_, AppState>,
) -> Result<HostGroup, ErrorPayload> {
    state
        .db
        .upsert_group(
            request.id,
            request.parent_id,
            request.name,
            request.sort_order.unwrap_or(0),
        )
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub fn host_group_delete(id: String, state: State<'_, AppState>) -> Result<(), ErrorPayload> {
    state
        .db
        .delete_group(&id)
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub fn host_upsert(
    request: HostUpsertRequest,
    state: State<'_, AppState>,
) -> Result<HostConfig, ErrorPayload> {
    let host_id = request
        .id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let proxy_secret_key = format!("proxy:{host_id}");

    // Normalize & validate proxy_json; proxy passwords are ONLY persisted in SecretStore.
    // Distinguishes omitted `proxyJson` (preserve existing proxy & secret) from explicit
    // `null`/empty string (clear proxy & delete stored proxy password).
    let normalized_proxy_json = match request.proxy_json {
        None => state
            .db
            .get_host(&host_id)
            .ok()
            .flatten()
            .and_then(|h| h.proxy_json),
        Some(maybe_raw) => match maybe_raw
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(raw) => {
                let mut proxy_cfg: ProxyConfig = serde_json::from_str(raw).map_err(|e| {
                    ErrorPayload::from(&CoreError::InvalidArgument(format!(
                        "invalid proxy configuration JSON: {e}"
                    )))
                })?;
                proxy_cfg.host = proxy_cfg.host.trim().to_string();
                proxy_cfg.username = proxy_cfg
                    .username
                    .map(|u| u.trim().to_string())
                    .filter(|u| !u.is_empty());
                proxy_cfg.validate().map_err(|e| ErrorPayload::from(&e))?;

                if request.clear_proxy_password.unwrap_or(false) {
                    let _ = state.secrets.delete(&proxy_secret_key);
                    proxy_cfg.has_password = false;
                } else if let Some(pwd) =
                    request.proxy_password.as_deref().filter(|p| !p.is_empty())
                {
                    state
                        .secrets
                        .set(&proxy_secret_key, pwd.as_bytes())
                        .map_err(|e| ErrorPayload::from(&e))?;
                    proxy_cfg.has_password = true;
                } else {
                    let existing_has_pwd = state
                        .secrets
                        .get(&proxy_secret_key)
                        .ok()
                        .flatten()
                        .is_some_and(|b| !b.is_empty())
                        || state
                            .db
                            .get_host(&host_id)
                            .ok()
                            .flatten()
                            .and_then(|h| h.proxy_json)
                            .and_then(|j| serde_json::from_str::<ProxyConfig>(&j).ok())
                            .is_some_and(|p| p.has_password);
                    proxy_cfg.has_password = existing_has_pwd;
                }

                let serialized = serde_json::to_string(&proxy_cfg)
                    .map_err(|e| ErrorPayload::from(&CoreError::Database(e.to_string())))?;
                Some(serialized)
            }
            None => {
                let _ = state.secrets.delete(&proxy_secret_key);
                None
            }
        },
    };

    let existing_host = state.db.get_host(&host_id).ok().flatten();
    let startup_command = match request.startup_command {
        Some(raw) => sanitize_startup_command(&raw),
        None => existing_host
            .as_ref()
            .map(|h| h.startup_command.clone())
            .unwrap_or_default(),
    };
    let env_color = match request.env_color {
        Some(raw) => normalize_env_color(&raw),
        None => existing_host
            .as_ref()
            .map(|h| h.env_color.clone())
            .unwrap_or_default(),
    };
    let auto_reconnect = request
        .auto_reconnect
        .unwrap_or_else(|| existing_host.as_ref().is_some_and(|h| h.auto_reconnect));

    let config = HostConfig {
        id: host_id,
        group_id: request.group_id,
        name: request.name,
        hostname: request.hostname,
        port: request.port,
        username: request.username,
        credential_id: request.credential_id,
        jump_host_id: request.jump_host_id,
        proxy_json: normalized_proxy_json,
        keepalive_sec: request.keepalive_sec.unwrap_or(30),
        history_enabled: request.history_enabled.unwrap_or(false),
        tags: request.tags.unwrap_or_default(),
        notes: request.notes.unwrap_or_default(),
        startup_command,
        env_color,
        auto_reconnect,
        created_at: 0,
        updated_at: 0,
    };
    let saved = state
        .db
        .upsert_host(config)
        .map_err(|e| ErrorPayload::from(&e))?;
    let _ = state.history_index.reload_from_db(&state.db);
    Ok(saved)
}

#[tauri::command]
pub fn host_delete(id: String, state: State<'_, AppState>) -> Result<(), ErrorPayload> {
    state.db.delete_host(&id).map_err(|e| ErrorPayload::from(&e))?;
    let _ = state.secrets.delete(&format!("proxy:{id}"));
    state.history_index.clear_history_in_memory(Some(&id));
    Ok(())
}

#[tauri::command]
pub fn credential_upsert(
    request: CredentialUpsertRequest,
    state: State<'_, AppState>,
) -> Result<CredentialMeta, ErrorPayload> {
    let cred_id = request
        .id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let existing = state
        .db
        .get_credential(&cred_id)
        .map_err(|e| ErrorPayload::from(&e))?;

    let secret_ref = format!("cred:{cred_id}");
    let pass_ref = format!("cred:{cred_id}:passphrase");
    let mut stored_ref = existing.as_ref().and_then(|c| c.secret_ref.clone());
    let mut key_fingerprint = existing.as_ref().and_then(|c| c.key_fingerprint.clone());
    let mut has_passphrase = existing.as_ref().is_some_and(|c| c.has_passphrase);

    if let Some(secret) = request.secret_value.as_deref() {
        if !secret.is_empty() {
            // For private keys, validate syntax and extract public key SHA256 fingerprint
            if request.auth_type == "private_key" {
                let pass_opt = request
                    .passphrase
                    .as_deref()
                    .filter(|p| !p.is_empty());
                if let Ok(key) = ssh_core::ssh::decode_private_key_fingerprint(secret, pass_opt) {
                    key_fingerprint = Some(key);
                }
            }
            state
                .secrets
                .set(&secret_ref, secret.as_bytes())
                .map_err(|e| ErrorPayload::from(&e))?;
            stored_ref = Some(secret_ref);
        }
    }

    if let Some(pass) = request.passphrase.as_deref() {
        if !pass.is_empty() {
            state
                .secrets
                .set(&pass_ref, pass.as_bytes())
                .map_err(|e| ErrorPayload::from(&e))?;
            has_passphrase = true;
        }
    }

    let meta = CredentialMeta {
        id: cred_id,
        name: request.name,
        auth_type: request.auth_type,
        secret_ref: stored_ref,
        key_fingerprint,
        has_passphrase,
        created_at: existing.as_ref().map_or(0, |c| c.created_at),
        updated_at: 0,
    };

    state
        .db
        .upsert_credential(meta)
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub fn credential_delete(id: String, state: State<'_, AppState>) -> Result<(), ErrorPayload> {
    if let Some(secret_ref) = state
        .db
        .delete_credential(&id)
        .map_err(|e| ErrorPayload::from(&e))?
    {
        let _ = state.secrets.delete(&secret_ref);
        let _ = state.secrets.delete(&format!("{secret_ref}:passphrase"));
    }
    Ok(())
}

#[tauri::command]
pub fn import_ssh_config_preview(
    custom_path: Option<String>,
) -> Result<Vec<ImportedSshHost>, ErrorPayload> {
    let path = match custom_path.filter(|p| !p.trim().is_empty()) {
        Some(p) => PathBuf::from(p),
        None => {
            let home = std::env::var_os("USERPROFILE")
                .or_else(|| std::env::var_os("HOME"))
                .map(PathBuf::from)
                .ok_or_else(|| {
                    ErrorPayload::from(&CoreError::ConfigImport(
                        "cannot locate user home directory".into(),
                    ))
                })?;
            home.join(".ssh").join("config")
        }
    };

    if !path.exists() {
        return Err(ErrorPayload::from(&CoreError::ConfigImport(format!(
            "SSH config file not found: {}",
            path.display()
        ))));
    }

    parse_ssh_config_file(&path).map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub fn import_ssh_hosts_commit(
    hosts: Vec<ImportedSshHost>,
    group_name: Option<String>,
    state: State<'_, AppState>,
) -> Result<usize, ErrorPayload> {
    let group_id = if let Some(gname) = group_name.filter(|s| !s.trim().is_empty()) {
        let g = state
            .db
            .upsert_group(None, None, gname, 50)
            .map_err(|e| ErrorPayload::from(&e))?;
        Some(g.id)
    } else {
        None
    };

    // Pre-seed alias -> host_id map with existing hosts so ProxyJump can reference them
    let mut alias_to_id: HashMap<String, String> = HashMap::new();
    if let Ok(existing) = state.db.list_hosts() {
        for h in existing {
            alias_to_id.insert(h.name.to_ascii_lowercase(), h.id);
        }
    }

    // Pass 1: create hosts and record newly assigned IDs
    let mut saved_items: Vec<(HostConfig, Option<String>)> = Vec::with_capacity(hosts.len());
    for item in hosts {
        let mut note_parts: Vec<String> = Vec::new();
        if let Some(id_file) = item.identity_file {
            note_parts.push(format!("IdentityFile: {id_file}"));
        }
        if let Some(ref pj) = item.proxy_jump {
            note_parts.push(format!("ProxyJump: {pj}"));
        }

        let cfg = HostConfig {
            id: String::new(),
            group_id: group_id.clone(),
            name: item.alias.clone(),
            hostname: item.hostname,
            port: item.port,
            username: item.username,
            credential_id: None,
            jump_host_id: None,
            proxy_json: None,
            keepalive_sec: 30,
            history_enabled: false,
            tags: vec!["imported".into()],
            notes: note_parts.join(" | "),
            startup_command: String::new(),
            env_color: String::new(),
            auto_reconnect: false,
            created_at: 0,
            updated_at: 0,
        };
        let saved = state
            .db
            .upsert_host(cfg)
            .map_err(|e| ErrorPayload::from(&e))?;
        alias_to_id.insert(saved.name.to_ascii_lowercase(), saved.id.clone());
        saved_items.push((saved, item.proxy_jump));
    }

    // Pass 2: link ProxyJump references (last hop in comma-separated list is direct jump parent)
    let imported_count = saved_items.len();
    for (mut saved, proxy_jump) in saved_items {
        let Some(pj_raw) = proxy_jump else {
            continue;
        };
        // OpenSSH `ProxyJump a,b` means connect to `a`, then `b`, then target;
        // so the target's immediate jump_host_id is the rightmost alias `b`.
        let jump_alias = pj_raw
            .split(',')
            .next_back()
            .unwrap_or("")
            .trim()
            .split('@')
            .next_back()
            .unwrap_or("")
            .split(':')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if let Some(jump_id) = alias_to_id.get(&jump_alias) {
            if jump_id != &saved.id {
                saved.jump_host_id = Some(jump_id.clone());
                let _ = state.db.upsert_host(saved);
            }
        }
    }

    let _ = state.history_index.reload_from_db(&state.db);
    Ok(imported_count)
}

#[tauri::command]
pub fn export_encrypted_bundle(
    app: AppHandle,
    file_path: String,
    passphrase: String,
    include_secrets: bool,
    state: State<'_, AppState>,
) -> Result<(), ErrorPayload> {
    let mut secrets_vec = Vec::new();
    if include_secrets {
        let creds = state
            .db
            .list_credentials()
            .map_err(|e| ErrorPayload::from(&e))?;
        for cred in creds {
            if let Some(sref) = &cred.secret_ref {
                if let Ok(Some(raw)) = state.secrets.get(sref) {
                    if let Ok(secret_utf8) = String::from_utf8(raw.to_vec()) {
                        let pass_utf8 = state
                            .secrets
                            .get(&format!("{sref}:passphrase"))
                            .ok()
                            .flatten()
                            .and_then(|b| String::from_utf8(b.to_vec()).ok());
                        secrets_vec.push(ExportedCredentialSecret {
                            credential_id: cred.id,
                            secret_utf8,
                            passphrase_utf8: pass_utf8,
                        });
                    }
                }
            }
        }
    }

    let envelope = state
        .db
        .export_encrypted_bundle(&passphrase, secrets_vec)
        .map_err(|e| ErrorPayload::from(&e))?;
    let json = serde_json::to_string_pretty(&envelope)
        .map_err(|e| ErrorPayload::from(&CoreError::Crypto(e.to_string())))?;
    mobile_fs::write_bytes(&app, &file_path, json.as_bytes())
        .map_err(|e| ErrorPayload::from(&e))?;
    Ok(())
}

#[tauri::command]
pub fn import_encrypted_bundle(
    app: AppHandle,
    file_path: String,
    passphrase: String,
    state: State<'_, AppState>,
) -> Result<BundleImportSummary, ErrorPayload> {
    let raw = mobile_fs::read_text_limited(&app, &file_path, 16 * 1024 * 1024)
        .map_err(|e| ErrorPayload::from(&e))?;
    let envelope: EncryptedEnvelope = serde_json::from_str(&raw)
        .map_err(|e| ErrorPayload::from(&CoreError::Crypto(format!("invalid bundle JSON: {e}"))))?;
    let payload = ssh_core::db::Database::decrypt_bundle(&envelope, &passphrase)
        .map_err(|e| ErrorPayload::from(&e))?;

    for g in &payload.groups {
        state
            .db
            .upsert_group(Some(g.id.clone()), g.parent_id.clone(), g.name.clone(), g.sort_order)
            .map_err(|e| ErrorPayload::from(&e))?;
    }
    for c in &payload.credentials {
        state
            .db
            .upsert_credential(c.clone())
            .map_err(|e| ErrorPayload::from(&e))?;
    }
    for s in &payload.secrets {
        let sref = format!("cred:{}", s.credential_id);
        let _ = state.secrets.set(&sref, s.secret_utf8.as_bytes());
        if let Some(pass) = &s.passphrase_utf8 {
            let _ = state
                .secrets
                .set(&format!("{sref}:passphrase"), pass.as_bytes());
        }
    }
    for h in &payload.hosts {
        state
            .db
            .upsert_host(h.clone())
            .map_err(|e| ErrorPayload::from(&e))?;
    }
    for pf in &payload.port_forward_rules {
        let _ = state.db.upsert_port_forward_rule(pf.clone());
    }
    for sn in &payload.snippets {
        state
            .db
            .upsert_snippet(sn.clone())
            .map_err(|e| ErrorPayload::from(&e))?;
    }

    let _ = state.history_index.reload_from_db(&state.db);
    Ok(BundleImportSummary {
        groups_imported: payload.groups.len(),
        credentials_imported: payload.credentials.len(),
        hosts_imported: payload.hosts.len(),
        snippets_imported: payload.snippets.len(),
    })
}

#[tauri::command]
pub fn settings_get(key: String, state: State<'_, AppState>) -> Result<Option<String>, ErrorPayload> {
    state
        .db
        .get_setting(&key)
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub fn settings_set(
    key: String,
    value_json: String,
    state: State<'_, AppState>,
) -> Result<(), ErrorPayload> {
    if key == "app_preferences_v1" {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&value_json) {
            if let Some(mins) = val.get("vaultAutoLockMinutes").and_then(|v| v.as_u64()) {
                let _ = state
                    .secrets
                    .set_fallback_idle_timeout_minutes(mins.min(1440) as u32);
            }
        }
    }
    state
        .db
        .set_setting(&key, &value_json)
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub fn read_local_key_file(app: AppHandle, file_path: String) -> Result<String, ErrorPayload> {
    mobile_fs::read_text_limited(&app, &file_path, 128 * 1024).map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub fn known_hosts_list(state: State<'_, AppState>) -> Result<Vec<KnownHostEntry>, ErrorPayload> {
    state
        .db
        .list_known_hosts()
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub fn known_hosts_delete(
    hostname: String,
    port: u16,
    key_type: String,
    state: State<'_, AppState>,
) -> Result<bool, ErrorPayload> {
    state
        .db
        .delete_known_host(&hostname, port, &key_type)
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub fn known_hosts_clear(state: State<'_, AppState>) -> Result<usize, ErrorPayload> {
    state
        .db
        .clear_known_hosts()
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub fn vault_status(state: State<'_, AppState>) -> VaultStatus {
    state.secrets.status()
}

#[tauri::command]
pub fn vault_setup_passphrase(
    passphrase: String,
    state: State<'_, AppState>,
) -> Result<VaultStatus, ErrorPayload> {
    state
        .secrets
        .setup_fallback_passphrase(&passphrase)
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub fn vault_unlock(
    passphrase: String,
    state: State<'_, AppState>,
) -> Result<VaultStatus, ErrorPayload> {
    state
        .secrets
        .unlock_fallback(&passphrase)
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub fn vault_change_passphrase(
    old_passphrase: Option<String>,
    new_passphrase: String,
    state: State<'_, AppState>,
) -> Result<VaultStatus, ErrorPayload> {
    state
        .secrets
        .change_fallback_passphrase(old_passphrase.as_deref(), &new_passphrase)
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub fn vault_lock(state: State<'_, AppState>) -> VaultStatus {
    state.secrets.lock_fallback()
}

#[tauri::command]
pub fn export_session_log(
    app: AppHandle,
    file_path: String,
    content: String,
) -> Result<usize, ErrorPayload> {
    const MAX_LOG_BYTES: usize = 32 * 1024 * 1024;
    if content.len() > MAX_LOG_BYTES {
        return Err(ErrorPayload::from(&CoreError::InvalidArgument(
            "session log exceeds 32 MB export limit".into(),
        )));
    }
    let bytes = content.len();
    mobile_fs::write_bytes(&app, &file_path, content.as_bytes())
        .map_err(|e| ErrorPayload::from(&e))?;
    Ok(bytes)
}

#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), ErrorPayload> {
    let trimmed = url.trim();
    if trimmed.is_empty()
        || trimmed.len() > 2048
        || !(trimmed.starts_with("https://") || trimmed.starts_with("http://"))
        || trimmed
            .chars()
            .any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(ErrorPayload::from(&CoreError::InvalidArgument(
            "only valid http:// or https:// URLs can be opened externally".into(),
        )));
    }

    #[cfg(target_os = "windows")]
    let status = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", trimmed])
        .spawn();

    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("open").arg(trimmed).spawn();

    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android", target_os = "ios"))))]
    let status = std::process::Command::new("xdg-open").arg(trimmed).spawn();

    #[cfg(any(target_os = "android", target_os = "ios"))]
    let status: std::io::Result<std::process::Child> = Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "use mobile native bridge for external URLs",
    ));

    status
        .map(|_| ())
        .map_err(|e| ErrorPayload::from(&CoreError::Io(e)))
}
