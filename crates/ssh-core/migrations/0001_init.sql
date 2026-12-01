PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;

-- 1. 主机分组（支持嵌套）
CREATE TABLE IF NOT EXISTS host_groups (
    id          TEXT PRIMARY KEY,
    parent_id   TEXT REFERENCES host_groups(id) ON DELETE CASCADE,
    name        TEXT NOT NULL,
    sort_order  INTEGER NOT NULL DEFAULT 0,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL
);

-- 2. 独立凭据/密钥库（严禁保存明文，实际密钥/密码由 SecretStore 按 secret_ref 存储）
CREATE TABLE IF NOT EXISTS credentials (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    auth_type       TEXT NOT NULL CHECK (auth_type IN ('password', 'private_key', 'agent', 'keyboard_interactive')),
    secret_ref      TEXT,
    key_fingerprint TEXT,
    has_passphrase  INTEGER NOT NULL DEFAULT 0,
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL
);

-- 3. 主机配置
CREATE TABLE IF NOT EXISTS hosts (
    id              TEXT PRIMARY KEY,
    group_id        TEXT REFERENCES host_groups(id) ON DELETE SET NULL,
    name            TEXT NOT NULL,
    hostname        TEXT NOT NULL,
    port            INTEGER NOT NULL DEFAULT 22,
    username        TEXT NOT NULL,
    credential_id   TEXT REFERENCES credentials(id) ON DELETE SET NULL,
    jump_host_id    TEXT REFERENCES hosts(id) ON DELETE SET NULL,
    proxy_json      TEXT,
    keepalive_sec   INTEGER NOT NULL DEFAULT 30,
    history_enabled INTEGER NOT NULL DEFAULT 0,
    tags_json       TEXT NOT NULL DEFAULT '[]',
    notes           TEXT NOT NULL DEFAULT '',
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL
);

-- 4. 已知主机密钥指纹（TOFU 校验）
CREATE TABLE IF NOT EXISTS known_hosts (
    hostname           TEXT NOT NULL,
    port               INTEGER NOT NULL,
    key_type           TEXT NOT NULL,
    fingerprint_sha256 TEXT NOT NULL,
    public_key_b64     TEXT NOT NULL,
    first_seen_at      INTEGER NOT NULL,
    last_seen_at       INTEGER NOT NULL,
    PRIMARY KEY (hostname, port, key_type)
);

-- 5. 用户收藏 / 命令片段（Snippets，跨主机复用，支持 {{var}} 占位符）
CREATE TABLE IF NOT EXISTS snippets (
    id          TEXT PRIMARY KEY,
    title       TEXT NOT NULL,
    command     TEXT NOT NULL,
    scope_type  TEXT NOT NULL CHECK (scope_type IN ('global', 'group', 'host')),
    scope_id    TEXT,
    tags_json   TEXT NOT NULL DEFAULT '[]',
    use_count   INTEGER NOT NULL DEFAULT 0,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL
);

-- 6. 命令栏历史记录（仅记录命令栏主动填入且通过脱敏检查的单行文本）
CREATE TABLE IF NOT EXISTS command_history (
    id            TEXT PRIMARY KEY,
    host_id       TEXT NOT NULL REFERENCES hosts(id) ON DELETE CASCADE,
    username      TEXT NOT NULL,
    command       TEXT NOT NULL,
    command_head  TEXT NOT NULL,
    use_count     INTEGER NOT NULL DEFAULT 1,
    last_used_at  INTEGER NOT NULL,
    UNIQUE (host_id, username, command)
);

CREATE INDEX IF NOT EXISTS idx_history_host_user_used
    ON command_history (host_id, username, last_used_at DESC);

CREATE INDEX IF NOT EXISTS idx_history_head
    ON command_history (command_head);

-- 7. 应用配置（KV）
CREATE TABLE IF NOT EXISTS app_settings (
    key        TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
