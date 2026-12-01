use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use ssh_core::config_import::{parse_ssh_config, ImportedSshHost};
use ssh_core::crypto::EncryptedEnvelope;
use ssh_core::db::{
    CredentialMeta, ExportedCredentialSecret, HostConfig, HostGroup, HostTreeSnapshot,
};
use ssh_core::error::{CoreError, ErrorPayload};
use tauri::State;
use uuid::Uuid;

use crate::state::AppState;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupUpsertRequest {
    pub id: Option<String>,
    pub parent_id: Option<String>,
    pub name: String,
    pub sort_order: Option<i32>,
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
    pub keepalive_sec: Option<u32>,
    pub history_enabled: Option<bool>,
    pub tags: Option<Vec<String>>,
    pub notes: Option<String>,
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
    let config = HostConfig {
        id: request.id.unwrap_or_default(),
        group_id: request.group_id,
        name: request.name,
        hostname: request.hostname,
        port: request.port,
        username: request.username,
        credential_id: request.credential_id,
        jump_host_id: request.jump_host_id,
        proxy_json: None,
        keepalive_sec: request.keepalive_sec.unwrap_or(30),
        history_enabled: request.history_enabled.unwrap_or(false),
        tags: request.tags.unwrap_or_default(),
        notes: request.notes.unwrap_or_default(),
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

    let content = std::fs::read_to_string(&path)
        .map_err(|e| ErrorPayload::from(&CoreError::ConfigImport(e.to_string())))?;
    Ok(parse_ssh_config(&content))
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

    let mut count = 0usize;
    for item in hosts {
        let cfg = HostConfig {
            id: String::new(),
            group_id: group_id.clone(),
            name: item.alias,
            hostname: item.hostname,
            port: item.port,
            username: item.username,
            credential_id: None,
            jump_host_id: None,
            proxy_json: None,
            keepalive_sec: 30,
            history_enabled: false,
            tags: vec!["imported".into()],
            notes: item
                .identity_file
                .map(|f| format!("IdentityFile: {f}"))
                .unwrap_or_default(),
            created_at: 0,
            updated_at: 0,
        };
        state
            .db
            .upsert_host(cfg)
            .map_err(|e| ErrorPayload::from(&e))?;
        count += 1;
    }

    let _ = state.history_index.reload_from_db(&state.db);
    Ok(count)
}

#[tauri::command]
pub fn export_encrypted_bundle(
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
    std::fs::write(&file_path, json).map_err(|e| ErrorPayload::from(&CoreError::Io(e)))?;
    Ok(())
}

#[tauri::command]
pub fn import_encrypted_bundle(
    file_path: String,
    passphrase: String,
    state: State<'_, AppState>,
) -> Result<BundleImportSummary, ErrorPayload> {
    let raw = std::fs::read_to_string(&file_path)
        .map_err(|e| ErrorPayload::from(&CoreError::Io(e)))?;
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
    state
        .db
        .set_setting(&key, &value_json)
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub fn read_local_key_file(file_path: String) -> Result<String, ErrorPayload> {
    let path = PathBuf::from(&file_path);
    let meta = std::fs::metadata(&path)
        .map_err(|e| ErrorPayload::from(&CoreError::Io(e)))?;
    if meta.len() > 128 * 1024 {
        return Err(ErrorPayload::from(&CoreError::InvalidArgument(
            "private key file exceeds 128 KB limit".into(),
        )));
    }
    std::fs::read_to_string(&path).map_err(|e| ErrorPayload::from(&CoreError::Io(e)))
}
