use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::crypto::{decrypt_with_passphrase, encrypt_with_passphrase, EncryptedEnvelope};
use crate::error::CoreError;
use crate::ssh::{HostKeyRecord, KnownHostsStore, PortForwardKind};
use crate::{INIT_MIGRATION_SQL, PORT_FORWARDS_MIGRATION_SQL};

/// Validates and normalizes the per-host environment tag color.
pub fn normalize_env_color(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "prod" => "prod".to_string(),
        "staging" => "staging".to_string(),
        "dev" => "dev".to_string(),
        "test" => "test".to_string(),
        _ => String::new(),
    }
}

/// Sanitizes a per-host single-line startup command by stripping control characters (incl. CR/LF).
pub fn sanitize_startup_command(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

pub fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HostGroup {
    pub id: String,
    pub parent_id: Option<String>,
    pub name: String,
    pub sort_order: i32,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CredentialMeta {
    pub id: String,
    pub name: String,
    pub auth_type: String,
    pub secret_ref: Option<String>,
    pub key_fingerprint: Option<String>,
    pub has_passphrase: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HostConfig {
    pub id: String,
    pub group_id: Option<String>,
    pub name: String,
    pub hostname: String,
    pub port: u16,
    pub username: String,
    pub credential_id: Option<String>,
    pub jump_host_id: Option<String>,
    pub proxy_json: Option<String>,
    pub keepalive_sec: u32,
    pub history_enabled: bool,
    pub tags: Vec<String>,
    pub notes: String,
    #[serde(default)]
    pub startup_command: String,
    #[serde(default)]
    pub env_color: String,
    #[serde(default)]
    pub auto_reconnect: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Snippet {
    pub id: String,
    pub title: String,
    pub command: String,
    pub scope_type: String,
    pub scope_id: Option<String>,
    pub tags: Vec<String>,
    pub use_count: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: String,
    pub host_id: String,
    pub username: String,
    pub command: String,
    pub command_head: String,
    pub use_count: i64,
    pub last_used_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KnownHostEntry {
    pub hostname: String,
    pub port: u16,
    pub key_type: String,
    pub fingerprint_sha256: String,
    pub public_key_openssh: String,
    pub first_seen_at: i64,
    pub last_seen_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PortForwardRule {
    pub id: String,
    pub host_id: String,
    pub name: String,
    pub kind: String,
    pub bind_host: String,
    pub bind_port: u16,
    pub target_host: String,
    pub target_port: u16,
    pub auto_start: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostTreeSnapshot {
    pub groups: Vec<HostGroup>,
    pub hosts: Vec<HostConfig>,
    pub credentials: Vec<CredentialMeta>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedCredentialSecret {
    pub credential_id: String,
    pub secret_utf8: String,
    pub passphrase_utf8: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportBundlePayload {
    pub version: u32,
    pub exported_at: i64,
    pub groups: Vec<HostGroup>,
    pub credentials: Vec<CredentialMeta>,
    pub hosts: Vec<HostConfig>,
    pub snippets: Vec<Snippet>,
    #[serde(default)]
    pub port_forward_rules: Vec<PortForwardRule>,
    pub secrets: Vec<ExportedCredentialSecret>,
}

/// Thread-safe SQLite repository backing host trees, credentials metadata, known_hosts,
/// snippets, command history, and app settings.
#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, CoreError> {
        if let Some(parent) = path.as_ref().parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(path).map_err(|e| CoreError::Database(e.to_string()))?;
        Self::init_connection(conn)
    }

    pub fn open_in_memory() -> Result<Self, CoreError> {
        let conn = Connection::open_in_memory().map_err(|e| CoreError::Database(e.to_string()))?;
        Self::init_connection(conn)
    }

    fn init_connection(conn: Connection) -> Result<Self, CoreError> {
        conn.execute_batch(INIT_MIGRATION_SQL)
            .map_err(|e| CoreError::Database(format!("migration failed: {e}")))?;
        conn.execute_batch(PORT_FORWARDS_MIGRATION_SQL)
            .map_err(|e| CoreError::Database(format!("port forwards migration failed: {e}")))?;
        Self::ensure_host_enhancement_columns(&conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    fn ensure_host_enhancement_columns(conn: &Connection) -> Result<(), CoreError> {
        let mut stmt = conn
            .prepare("PRAGMA table_info(hosts)")
            .map_err(|e| CoreError::Database(format!("inspect hosts table failed: {e}")))?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(1))
            .map_err(|e| CoreError::Database(format!("query hosts columns failed: {e}")))?;
        let mut existing_cols = HashSet::new();
        for row in rows {
            existing_cols
                .insert(row.map_err(|e| CoreError::Database(format!("read column name failed: {e}")))?);
        }

        let migrations = [
            (
                "startup_command",
                "ALTER TABLE hosts ADD COLUMN startup_command TEXT NOT NULL DEFAULT ''",
            ),
            (
                "env_color",
                "ALTER TABLE hosts ADD COLUMN env_color TEXT NOT NULL DEFAULT ''",
            ),
            (
                "auto_reconnect",
                "ALTER TABLE hosts ADD COLUMN auto_reconnect INTEGER NOT NULL DEFAULT 0",
            ),
        ];
        for (col, ddl) in migrations {
            if !existing_cols.contains(col) {
                conn.execute(ddl, []).map_err(|e| {
                    CoreError::Database(format!("host enhancements migration ({col}) failed: {e}"))
                })?;
            }
        }
        Ok(())
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, CoreError> {
        self.conn
            .lock()
            .map_err(|_| CoreError::Database("database mutex poisoned".into()))
    }

    // ---- Host Groups ----

    pub fn list_groups(&self) -> Result<Vec<HostGroup>, CoreError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, parent_id, name, sort_order, created_at, updated_at
                 FROM host_groups ORDER BY sort_order ASC, name ASC",
            )
            .map_err(|e| CoreError::Database(e.to_string()))?;

        let rows = stmt
            .query_map([], |r| {
                Ok(HostGroup {
                    id: r.get(0)?,
                    parent_id: r.get(1)?,
                    name: r.get(2)?,
                    sort_order: r.get(3)?,
                    created_at: r.get(4)?,
                    updated_at: r.get(5)?,
                })
            })
            .map_err(|e| CoreError::Database(e.to_string()))?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| CoreError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn upsert_group(
        &self,
        id: Option<String>,
        parent_id: Option<String>,
        name: String,
        sort_order: i32,
    ) -> Result<HostGroup, CoreError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(CoreError::InvalidArgument("group name cannot be empty".into()));
        }
        let now = now_unix_secs();
        let group_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO host_groups (id, parent_id, name, sort_order, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)
             ON CONFLICT(id) DO UPDATE SET
               parent_id = excluded.parent_id,
               name = excluded.name,
               sort_order = excluded.sort_order,
               updated_at = excluded.updated_at",
            params![group_id, parent_id, trimmed, sort_order, now],
        )
        .map_err(|e| CoreError::Database(e.to_string()))?;

        Ok(HostGroup {
            id: group_id,
            parent_id,
            name: trimmed.to_string(),
            sort_order,
            created_at: now,
            updated_at: now,
        })
    }

    pub fn delete_group(&self, id: &str) -> Result<(), CoreError> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM host_groups WHERE id = ?1", params![id])
            .map_err(|e| CoreError::Database(e.to_string()))?;
        Ok(())
    }

    // ---- Credentials Metadata ----

    pub fn list_credentials(&self) -> Result<Vec<CredentialMeta>, CoreError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, auth_type, secret_ref, key_fingerprint, has_passphrase, created_at, updated_at
                 FROM credentials ORDER BY updated_at DESC, name ASC",
            )
            .map_err(|e| CoreError::Database(e.to_string()))?;

        let rows = stmt
            .query_map([], |r| {
                Ok(CredentialMeta {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    auth_type: r.get(2)?,
                    secret_ref: r.get(3)?,
                    key_fingerprint: r.get(4)?,
                    has_passphrase: r.get::<_, i64>(5)? != 0,
                    created_at: r.get(6)?,
                    updated_at: r.get(7)?,
                })
            })
            .map_err(|e| CoreError::Database(e.to_string()))?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| CoreError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn get_credential(&self, id: &str) -> Result<Option<CredentialMeta>, CoreError> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT id, name, auth_type, secret_ref, key_fingerprint, has_passphrase, created_at, updated_at
             FROM credentials WHERE id = ?1",
            params![id],
            |r| {
                Ok(CredentialMeta {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    auth_type: r.get(2)?,
                    secret_ref: r.get(3)?,
                    key_fingerprint: r.get(4)?,
                    has_passphrase: r.get::<_, i64>(5)? != 0,
                    created_at: r.get(6)?,
                    updated_at: r.get(7)?,
                })
            },
        )
        .optional()
        .map_err(|e| CoreError::Database(e.to_string()))
    }

    pub fn upsert_credential(&self, cred: CredentialMeta) -> Result<CredentialMeta, CoreError> {
        let now = now_unix_secs();
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO credentials (id, name, auth_type, secret_ref, key_fingerprint, has_passphrase, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               auth_type = excluded.auth_type,
               secret_ref = excluded.secret_ref,
               key_fingerprint = excluded.key_fingerprint,
               has_passphrase = excluded.has_passphrase,
               updated_at = excluded.updated_at",
            params![
                cred.id,
                cred.name.trim(),
                cred.auth_type,
                cred.secret_ref,
                cred.key_fingerprint,
                i64::from(cred.has_passphrase),
                if cred.created_at > 0 { cred.created_at } else { now },
                now,
            ],
        )
        .map_err(|e| CoreError::Database(e.to_string()))?;

        Ok(CredentialMeta {
            updated_at: now,
            ..cred
        })
    }

    pub fn delete_credential(&self, id: &str) -> Result<Option<String>, CoreError> {
        let existing = self.get_credential(id)?;
        let conn = self.lock()?;
        conn.execute("DELETE FROM credentials WHERE id = ?1", params![id])
            .map_err(|e| CoreError::Database(e.to_string()))?;
        Ok(existing.and_then(|c| c.secret_ref))
    }

    // ---- Hosts ----

    pub fn list_hosts(&self) -> Result<Vec<HostConfig>, CoreError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, group_id, name, hostname, port, username, credential_id,
                        jump_host_id, proxy_json, keepalive_sec, history_enabled,
                        tags_json, notes, startup_command, env_color, auto_reconnect,
                        created_at, updated_at
                 FROM hosts ORDER BY name ASC",
            )
            .map_err(|e| CoreError::Database(e.to_string()))?;

        let rows = stmt
            .query_map([], map_host_row)
            .map_err(|e| CoreError::Database(e.to_string()))?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| CoreError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn get_host(&self, id: &str) -> Result<Option<HostConfig>, CoreError> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT id, group_id, name, hostname, port, username, credential_id,
                    jump_host_id, proxy_json, keepalive_sec, history_enabled,
                    tags_json, notes, startup_command, env_color, auto_reconnect,
                    created_at, updated_at
             FROM hosts WHERE id = ?1",
            params![id],
            map_host_row,
        )
        .optional()
        .map_err(|e| CoreError::Database(e.to_string()))
    }

    pub fn upsert_host(&self, mut host: HostConfig) -> Result<HostConfig, CoreError> {
        if host.name.trim().is_empty() || host.hostname.trim().is_empty() || host.username.trim().is_empty() {
            return Err(CoreError::InvalidArgument(
                "host name, hostname, and username are required".into(),
            ));
        }
        if host.port == 0 {
            return Err(CoreError::InvalidArgument("port must be 1..=65535".into()));
        }
        let now = now_unix_secs();
        if host.id.trim().is_empty() {
            host.id = Uuid::new_v4().to_string();
        }
        if host.created_at <= 0 {
            host.created_at = now;
        }
        host.updated_at = now;
        host.startup_command = sanitize_startup_command(&host.startup_command);
        host.env_color = normalize_env_color(&host.env_color);

        let tags_json = serde_json::to_string(&host.tags)
            .map_err(|e| CoreError::Database(e.to_string()))?;

        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO hosts (
                id, group_id, name, hostname, port, username, credential_id,
                jump_host_id, proxy_json, keepalive_sec, history_enabled,
                tags_json, notes, startup_command, env_color, auto_reconnect,
                created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
             ON CONFLICT(id) DO UPDATE SET
                group_id = excluded.group_id,
                name = excluded.name,
                hostname = excluded.hostname,
                port = excluded.port,
                username = excluded.username,
                credential_id = excluded.credential_id,
                jump_host_id = excluded.jump_host_id,
                proxy_json = excluded.proxy_json,
                keepalive_sec = excluded.keepalive_sec,
                history_enabled = excluded.history_enabled,
                tags_json = excluded.tags_json,
                notes = excluded.notes,
                startup_command = excluded.startup_command,
                env_color = excluded.env_color,
                auto_reconnect = excluded.auto_reconnect,
                updated_at = excluded.updated_at",
            params![
                host.id,
                host.group_id,
                host.name.trim(),
                host.hostname.trim(),
                i64::from(host.port),
                host.username.trim(),
                host.credential_id,
                host.jump_host_id,
                host.proxy_json,
                i64::from(host.keepalive_sec),
                i64::from(host.history_enabled),
                tags_json,
                host.notes,
                host.startup_command,
                host.env_color,
                i64::from(host.auto_reconnect),
                host.created_at,
                host.updated_at,
            ],
        )
        .map_err(|e| CoreError::Database(e.to_string()))?;

        Ok(host)
    }

    pub fn delete_host(&self, id: &str) -> Result<(), CoreError> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM hosts WHERE id = ?1", params![id])
            .map_err(|e| CoreError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn load_host_tree(&self) -> Result<HostTreeSnapshot, CoreError> {
        Ok(HostTreeSnapshot {
            groups: self.list_groups()?,
            hosts: self.list_hosts()?,
            credentials: self.list_credentials()?,
        })
    }

    // ---- Known Hosts ----

    pub fn lookup_known_host(
        &self,
        hostname: &str,
        port: u16,
        key_type: &str,
    ) -> Result<Option<HostKeyRecord>, CoreError> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT hostname, port, key_type, fingerprint_sha256, public_key_b64
             FROM known_hosts WHERE hostname = ?1 AND port = ?2 AND key_type = ?3",
            params![hostname, i64::from(port), key_type],
            |r| {
                Ok(HostKeyRecord {
                    hostname: r.get(0)?,
                    port: r.get::<_, i64>(1)? as u16,
                    key_type: r.get(2)?,
                    fingerprint_sha256: r.get(3)?,
                    public_key_openssh: r.get(4)?,
                })
            },
        )
        .optional()
        .map_err(|e| CoreError::Database(e.to_string()))
    }

    pub fn upsert_known_host(&self, record: &HostKeyRecord) -> Result<(), CoreError> {
        let now = now_unix_secs();
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO known_hosts (hostname, port, key_type, fingerprint_sha256, public_key_b64, first_seen_at, last_seen_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
             ON CONFLICT(hostname, port, key_type) DO UPDATE SET
               fingerprint_sha256 = excluded.fingerprint_sha256,
               public_key_b64 = excluded.public_key_b64,
               last_seen_at = excluded.last_seen_at",
            params![
                record.hostname,
                i64::from(record.port),
                record.key_type,
                record.fingerprint_sha256,
                record.public_key_openssh,
                now,
            ],
        )
        .map_err(|e| CoreError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn list_known_hosts(&self) -> Result<Vec<KnownHostEntry>, CoreError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT hostname, port, key_type, fingerprint_sha256, public_key_b64, first_seen_at, last_seen_at
                 FROM known_hosts ORDER BY last_seen_at DESC, hostname ASC, port ASC",
            )
            .map_err(|e| CoreError::Database(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| {
                Ok(KnownHostEntry {
                    hostname: r.get(0)?,
                    port: r.get::<_, i64>(1)? as u16,
                    key_type: r.get(2)?,
                    fingerprint_sha256: r.get(3)?,
                    public_key_openssh: r.get(4)?,
                    first_seen_at: r.get(5)?,
                    last_seen_at: r.get(6)?,
                })
            })
            .map_err(|e| CoreError::Database(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Database(e.to_string()))
    }

    pub fn delete_known_host(
        &self,
        hostname: &str,
        port: u16,
        key_type: &str,
    ) -> Result<bool, CoreError> {
        let conn = self.lock()?;
        let affected = conn
            .execute(
                "DELETE FROM known_hosts WHERE hostname = ?1 AND port = ?2 AND key_type = ?3",
                params![hostname, i64::from(port), key_type],
            )
            .map_err(|e| CoreError::Database(e.to_string()))?;
        Ok(affected > 0)
    }

    pub fn clear_known_hosts(&self) -> Result<usize, CoreError> {
        let conn = self.lock()?;
        let affected = conn
            .execute("DELETE FROM known_hosts", [])
            .map_err(|e| CoreError::Database(e.to_string()))?;
        Ok(affected)
    }

    // ---- Snippets ----

    pub fn list_snippets(&self) -> Result<Vec<Snippet>, CoreError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, title, command, scope_type, scope_id, tags_json, use_count, created_at, updated_at
                 FROM snippets ORDER BY use_count DESC, updated_at DESC",
            )
            .map_err(|e| CoreError::Database(e.to_string()))?;

        let rows = stmt
            .query_map([], |r| {
                let tags_raw: String = r.get(5)?;
                let tags = serde_json::from_str(&tags_raw).unwrap_or_default();
                Ok(Snippet {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    command: r.get(2)?,
                    scope_type: r.get(3)?,
                    scope_id: r.get(4)?,
                    tags,
                    use_count: r.get(6)?,
                    created_at: r.get(7)?,
                    updated_at: r.get(8)?,
                })
            })
            .map_err(|e| CoreError::Database(e.to_string()))?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| CoreError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn upsert_snippet(&self, mut snippet: Snippet) -> Result<Snippet, CoreError> {
        if snippet.title.trim().is_empty() || snippet.command.trim().is_empty() {
            return Err(CoreError::InvalidArgument(
                "snippet title and command cannot be empty".into(),
            ));
        }
        let now = now_unix_secs();
        if snippet.id.trim().is_empty() {
            snippet.id = Uuid::new_v4().to_string();
        }
        if snippet.created_at <= 0 {
            snippet.created_at = now;
        }
        snippet.updated_at = now;
        let tags_json = serde_json::to_string(&snippet.tags)
            .map_err(|e| CoreError::Database(e.to_string()))?;

        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO snippets (id, title, command, scope_type, scope_id, tags_json, use_count, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(id) DO UPDATE SET
               title = excluded.title,
               command = excluded.command,
               scope_type = excluded.scope_type,
               scope_id = excluded.scope_id,
               tags_json = excluded.tags_json,
               use_count = excluded.use_count,
               updated_at = excluded.updated_at",
            params![
                snippet.id,
                snippet.title.trim(),
                snippet.command.trim(),
                snippet.scope_type,
                snippet.scope_id,
                tags_json,
                snippet.use_count,
                snippet.created_at,
                snippet.updated_at,
            ],
        )
        .map_err(|e| CoreError::Database(e.to_string()))?;
        Ok(snippet)
    }

    pub fn delete_snippet(&self, id: &str) -> Result<(), CoreError> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM snippets WHERE id = ?1", params![id])
            .map_err(|e| CoreError::Database(e.to_string()))?;
        Ok(())
    }

    // ---- Command History ----

    pub fn record_history(
        &self,
        host_id: &str,
        username: &str,
        command: &str,
    ) -> Result<HistoryEntry, CoreError> {
        let now = now_unix_secs();
        let command_head = command
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string();
        let id = Uuid::new_v4().to_string();
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO command_history (id, host_id, username, command, command_head, use_count, last_used_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6)
             ON CONFLICT(host_id, username, command) DO UPDATE SET
               use_count = command_history.use_count + 1,
               last_used_at = excluded.last_used_at",
            params![id, host_id, username, command, command_head, now],
        )
        .map_err(|e| CoreError::Database(e.to_string()))?;

        let entry = conn
            .query_row(
                "SELECT id, host_id, username, command, command_head, use_count, last_used_at
                 FROM command_history WHERE host_id = ?1 AND username = ?2 AND command = ?3",
                params![host_id, username, command],
                |r| {
                    Ok(HistoryEntry {
                        id: r.get(0)?,
                        host_id: r.get(1)?,
                        username: r.get(2)?,
                        command: r.get(3)?,
                        command_head: r.get(4)?,
                        use_count: r.get(5)?,
                        last_used_at: r.get(6)?,
                    })
                },
            )
            .map_err(|e| CoreError::Database(e.to_string()))?;

        Ok(entry)
    }

    pub fn list_all_history(&self) -> Result<Vec<HistoryEntry>, CoreError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, host_id, username, command, command_head, use_count, last_used_at
                 FROM command_history ORDER BY last_used_at DESC",
            )
            .map_err(|e| CoreError::Database(e.to_string()))?;

        let rows = stmt
            .query_map([], |r| {
                Ok(HistoryEntry {
                    id: r.get(0)?,
                    host_id: r.get(1)?,
                    username: r.get(2)?,
                    command: r.get(3)?,
                    command_head: r.get(4)?,
                    use_count: r.get(5)?,
                    last_used_at: r.get(6)?,
                })
            })
            .map_err(|e| CoreError::Database(e.to_string()))?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| CoreError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn delete_history_entry(&self, id: &str) -> Result<(), CoreError> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM command_history WHERE id = ?1", params![id])
            .map_err(|e| CoreError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn clear_history(&self, host_id: Option<&str>) -> Result<(), CoreError> {
        let conn = self.lock()?;
        match host_id {
            Some(hid) => conn.execute("DELETE FROM command_history WHERE host_id = ?1", params![hid]),
            None => conn.execute("DELETE FROM command_history", []),
        }
        .map_err(|e| CoreError::Database(e.to_string()))?;
        Ok(())
    }

    // ---- Port Forward Rules ----

    pub fn list_port_forward_rules(&self, host_id: &str) -> Result<Vec<PortForwardRule>, CoreError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, host_id, name, kind, bind_host, bind_port, target_host, target_port,
                        auto_start, created_at, updated_at
                 FROM port_forward_rules
                 WHERE host_id = ?1
                 ORDER BY created_at ASC, name ASC",
            )
            .map_err(|e| CoreError::Database(e.to_string()))?;

        let rows = stmt
            .query_map(params![host_id], map_port_forward_rule_row)
            .map_err(|e| CoreError::Database(e.to_string()))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Database(e.to_string()))
    }

    pub fn list_all_port_forward_rules(&self) -> Result<Vec<PortForwardRule>, CoreError> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, host_id, name, kind, bind_host, bind_port, target_host, target_port,
                        auto_start, created_at, updated_at
                 FROM port_forward_rules
                 ORDER BY host_id ASC, created_at ASC",
            )
            .map_err(|e| CoreError::Database(e.to_string()))?;

        let rows = stmt
            .query_map([], map_port_forward_rule_row)
            .map_err(|e| CoreError::Database(e.to_string()))?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Database(e.to_string()))
    }

    pub fn upsert_port_forward_rule(
        &self,
        mut rule: PortForwardRule,
    ) -> Result<PortForwardRule, CoreError> {
        if rule.host_id.trim().is_empty() {
            return Err(CoreError::InvalidArgument(
                "port forward rule host_id is required".into(),
            ));
        }
        if rule.name.trim().is_empty() {
            return Err(CoreError::InvalidArgument(
                "port forward rule name is required".into(),
            ));
        }
        let kind = PortForwardKind::parse(&rule.kind)?;
        rule.kind = kind.as_str().to_string();
        rule.name = rule.name.trim().to_string();
        rule.bind_host = if rule.bind_host.trim().is_empty() {
            "127.0.0.1".to_string()
        } else {
            rule.bind_host.trim().to_string()
        };

        match kind {
            PortForwardKind::Local | PortForwardKind::Remote => {
                rule.target_host = rule.target_host.trim().to_string();
                if rule.target_host.is_empty() {
                    return Err(CoreError::InvalidArgument(
                        "target host is required for local/remote port forwarding".into(),
                    ));
                }
                if rule.target_port == 0 {
                    return Err(CoreError::InvalidArgument(
                        "target port must be 1..=65535 for local/remote port forwarding".into(),
                    ));
                }
            }
            PortForwardKind::Dynamic => {
                rule.target_host.clear();
                rule.target_port = 0;
            }
        }

        let now = now_unix_secs();
        if rule.id.trim().is_empty() {
            rule.id = Uuid::new_v4().to_string();
        }
        if rule.created_at <= 0 {
            rule.created_at = now;
        }
        rule.updated_at = now;

        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO port_forward_rules (
                id, host_id, name, kind, bind_host, bind_port, target_host, target_port,
                auto_start, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(id) DO UPDATE SET
                host_id = excluded.host_id,
                name = excluded.name,
                kind = excluded.kind,
                bind_host = excluded.bind_host,
                bind_port = excluded.bind_port,
                target_host = excluded.target_host,
                target_port = excluded.target_port,
                auto_start = excluded.auto_start,
                updated_at = excluded.updated_at",
            params![
                rule.id,
                rule.host_id,
                rule.name,
                rule.kind,
                rule.bind_host,
                i64::from(rule.bind_port),
                rule.target_host,
                i64::from(rule.target_port),
                i64::from(rule.auto_start),
                rule.created_at,
                rule.updated_at,
            ],
        )
        .map_err(|e| CoreError::Database(e.to_string()))?;

        Ok(rule)
    }

    pub fn delete_port_forward_rule(&self, id: &str) -> Result<(), CoreError> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM port_forward_rules WHERE id = ?1", params![id])
            .map_err(|e| CoreError::Database(e.to_string()))?;
        Ok(())
    }

    // ---- Settings ----

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, CoreError> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT value_json FROM app_settings WHERE key = ?1",
            params![key],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| CoreError::Database(e.to_string()))
    }

    pub fn set_setting(&self, key: &str, value_json: &str) -> Result<(), CoreError> {
        let now = now_unix_secs();
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO app_settings (key, value_json, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET
               value_json = excluded.value_json,
               updated_at = excluded.updated_at",
            params![key, value_json, now],
        )
        .map_err(|e| CoreError::Database(e.to_string()))?;
        Ok(())
    }

    // ---- Encrypted Bundle Export / Import ----

    pub fn export_encrypted_bundle(
        &self,
        passphrase: &str,
        secrets: Vec<ExportedCredentialSecret>,
    ) -> Result<EncryptedEnvelope, CoreError> {
        let payload = ExportBundlePayload {
            version: 1,
            exported_at: now_unix_secs(),
            groups: self.list_groups()?,
            credentials: self.list_credentials()?,
            hosts: self.list_hosts()?,
            snippets: self.list_snippets()?,
            port_forward_rules: self.list_all_port_forward_rules()?,
            secrets,
        };
        let bytes = serde_json::to_vec(&payload)
            .map_err(|e| CoreError::Crypto(format!("serialize bundle failed: {e}")))?;
        encrypt_with_passphrase(&bytes, passphrase)
    }

    pub fn decrypt_bundle(
        envelope: &EncryptedEnvelope,
        passphrase: &str,
    ) -> Result<ExportBundlePayload, CoreError> {
        let plain = decrypt_with_passphrase(envelope, passphrase)?;
        serde_json::from_slice(&plain)
            .map_err(|e| CoreError::Crypto(format!("invalid bundle payload: {e}")))
    }
}

fn map_port_forward_rule_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<PortForwardRule> {
    Ok(PortForwardRule {
        id: r.get(0)?,
        host_id: r.get(1)?,
        name: r.get(2)?,
        kind: r.get(3)?,
        bind_host: r.get(4)?,
        bind_port: r.get::<_, i64>(5)? as u16,
        target_host: r.get(6)?,
        target_port: r.get::<_, i64>(7)? as u16,
        auto_start: r.get::<_, i64>(8)? != 0,
        created_at: r.get(9)?,
        updated_at: r.get(10)?,
    })
}

fn map_host_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<HostConfig> {
    let tags_raw: String = r.get(11)?;
    let tags = serde_json::from_str(&tags_raw).unwrap_or_default();
    Ok(HostConfig {
        id: r.get(0)?,
        group_id: r.get(1)?,
        name: r.get(2)?,
        hostname: r.get(3)?,
        port: r.get::<_, i64>(4)? as u16,
        username: r.get(5)?,
        credential_id: r.get(6)?,
        jump_host_id: r.get(7)?,
        proxy_json: r.get(8)?,
        keepalive_sec: r.get::<_, i64>(9)? as u32,
        history_enabled: r.get::<_, i64>(10)? != 0,
        tags,
        notes: r.get(12)?,
        startup_command: r.get(13)?,
        env_color: r.get(14)?,
        auto_reconnect: r.get::<_, i64>(15)? != 0,
        created_at: r.get(16)?,
        updated_at: r.get(17)?,
    })
}

/// SQLite-backed persistent implementation of `KnownHostsStore`.
pub struct SqliteKnownHostsStore {
    db: Database,
}

impl SqliteKnownHostsStore {
    pub fn new(db: Database) -> Self {
        Self { db }
    }
}

impl KnownHostsStore for SqliteKnownHostsStore {
    fn lookup(&self, hostname: &str, port: u16, key_type: &str) -> Option<HostKeyRecord> {
        self.db.lookup_known_host(hostname, port, key_type).ok().flatten()
    }

    fn upsert(&self, record: HostKeyRecord) {
        let _ = self.db.upsert_known_host(&record);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sqlite_crud_cascades_known_hosts_and_bundle_roundtrip() {
        let db = Database::open_in_memory().expect("in-memory db");

        let grp = db.upsert_group(None, None, "开发环境".into(), 1).unwrap();
        let cred = db
            .upsert_credential(CredentialMeta {
                id: "cred-ed".into(),
                name: "Dev Ed25519".into(),
                auth_type: "private_key".into(),
                secret_ref: Some("secret:cred-ed".into()),
                key_fingerprint: Some("SHA256:abc".into()),
                has_passphrase: false,
                created_at: 0,
                updated_at: 0,
            })
            .unwrap();

        let host = db
            .upsert_host(HostConfig {
                id: "host-1".into(),
                group_id: Some(grp.id.clone()),
                name: "dev-01".into(),
                hostname: "127.0.0.1".into(),
                port: 2221,
                username: "testuser".into(),
                credential_id: Some(cred.id.clone()),
                jump_host_id: None,
                proxy_json: None,
                keepalive_sec: 30,
                history_enabled: true,
                tags: vec!["dev".into()],
                notes: "local test".into(),
                startup_command: "  cd /opt/app && ls\n\r".into(),
                env_color: "PROD".into(),
                auto_reconnect: true,
                created_at: 0,
                updated_at: 0,
            })
            .unwrap();
        assert_eq!(host.startup_command, "cd /opt/app && ls");
        assert_eq!(host.env_color, "prod");
        assert!(host.auto_reconnect);
        let reloaded = db.get_host(&host.id).unwrap().unwrap();
        assert_eq!(reloaded.startup_command, "cd /opt/app && ls");
        assert_eq!(reloaded.env_color, "prod");
        assert!(reloaded.auto_reconnect);

        // KnownHosts persistent store
        let kh = SqliteKnownHostsStore::new(db.clone());
        kh.upsert(HostKeyRecord {
            hostname: "127.0.0.1".into(),
            port: 2221,
            key_type: "ssh-ed25519".into(),
            fingerprint_sha256: "SHA256:testfp".into(),
            public_key_openssh: "ssh-ed25519 AAAA".into(),
        });
        assert_eq!(
            kh.lookup("127.0.0.1", 2221, "ssh-ed25519")
                .unwrap()
                .fingerprint_sha256,
            "SHA256:testfp"
        );
        let kh_list = db.list_known_hosts().unwrap();
        assert_eq!(kh_list.len(), 1);
        assert_eq!(kh_list[0].hostname, "127.0.0.1");
        assert!(db.delete_known_host("127.0.0.1", 2221, "ssh-ed25519").unwrap());
        assert!(db.list_known_hosts().unwrap().is_empty());

        // History upsert increments use_count
        let h1 = db.record_history(&host.id, "testuser", "git status").unwrap();
        assert_eq!(h1.use_count, 1);
        let h2 = db.record_history(&host.id, "testuser", "git status").unwrap();
        assert_eq!(h2.use_count, 2);

        // Snippet + encrypted bundle export/decrypt
        db.upsert_snippet(Snippet {
            id: "snip-1".into(),
            title: "查看容器日志".into(),
            command: "docker logs -f {{container}}".into(),
            scope_type: "global".into(),
            scope_id: None,
            tags: vec!["docker".into()],
            use_count: 3,
            created_at: 0,
            updated_at: 0,
        })
        .unwrap();

        // Port forward rules CRUD + bundle roundtrip + cascade delete
        let pf = db
            .upsert_port_forward_rule(PortForwardRule {
                id: String::new(),
                host_id: host.id.clone(),
                name: "MySQL Tunnel".into(),
                kind: "local".into(),
                bind_host: "127.0.0.1".into(),
                bind_port: 13306,
                target_host: "127.0.0.1".into(),
                target_port: 3306,
                auto_start: true,
                created_at: 0,
                updated_at: 0,
            })
            .unwrap();
        let pf_list = db.list_port_forward_rules(&host.id).unwrap();
        assert_eq!(pf_list.len(), 1);
        assert_eq!(pf_list[0].id, pf.id);
        assert!(pf_list[0].auto_start);

        let env = db.export_encrypted_bundle("bundle-pw", vec![]).unwrap();
        let decoded = Database::decrypt_bundle(&env, "bundle-pw").unwrap();
        assert_eq!(decoded.groups.len(), 1);
        assert_eq!(decoded.hosts.len(), 1);
        assert_eq!(decoded.snippets.len(), 1);
        assert_eq!(decoded.port_forward_rules.len(), 1);
        assert_eq!(decoded.port_forward_rules[0].name, "MySQL Tunnel");

        // Deleting host cascades to command_history and port_forward_rules
        db.delete_host(&host.id).unwrap();
        assert!(db.list_all_history().unwrap().is_empty());
        assert!(db.list_all_port_forward_rules().unwrap().is_empty());
    }

    #[test]
    fn host_enhancements_migration_is_idempotent_and_backwards_compatible() {
        let dir = std::env::temp_dir().join(format!("termpulse_db_mig_{}", Uuid::new_v4()));
        let db_path = dir.join("termpulse.db");
        {
            let db = Database::open(&db_path).unwrap();
            db.upsert_host(HostConfig {
                id: "h-mig".into(),
                group_id: None,
                name: "prod-web".into(),
                hostname: "10.0.0.10".into(),
                port: 22,
                username: "ops".into(),
                credential_id: None,
                jump_host_id: None,
                proxy_json: None,
                keepalive_sec: 30,
                history_enabled: false,
                tags: vec![],
                notes: String::new(),
                startup_command: "cd /srv/app".into(),
                env_color: "staging".into(),
                auto_reconnect: true,
                created_at: 0,
                updated_at: 0,
            })
            .unwrap();
        }
        // Re-opening runs init_connection + ensure_host_enhancement_columns again
        let reopened = Database::open(&db_path).unwrap();
        let saved = reopened.get_host("h-mig").unwrap().unwrap();
        assert_eq!(saved.startup_command, "cd /srv/app");
        assert_eq!(saved.env_color, "staging");
        assert!(saved.auto_reconnect);

        // Pre-v1.2 HostConfig JSON without enhancement fields deserializes with safe defaults
        let legacy_json = r#"{
            "id": "legacy-1",
            "groupId": null,
            "name": "old",
            "hostname": "192.168.1.2",
            "port": 22,
            "username": "root",
            "credentialId": null,
            "jumpHostId": null,
            "proxyJson": null,
            "keepaliveSec": 30,
            "historyEnabled": false,
            "tags": [],
            "notes": "",
            "createdAt": 1,
            "updatedAt": 1
        }"#;
        let legacy: HostConfig = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(legacy.startup_command, "");
        assert_eq!(legacy.env_color, "");
        assert!(!legacy.auto_reconnect);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
