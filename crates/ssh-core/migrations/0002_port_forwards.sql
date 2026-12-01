-- 8. SSH 端口转发持久化规则（Local -L / Remote -R / Dynamic SOCKS5 -D）
CREATE TABLE IF NOT EXISTS port_forward_rules (
    id           TEXT PRIMARY KEY,
    host_id      TEXT NOT NULL REFERENCES hosts(id) ON DELETE CASCADE,
    name         TEXT NOT NULL,
    kind         TEXT NOT NULL CHECK (kind IN ('local', 'remote', 'dynamic')),
    bind_host    TEXT NOT NULL DEFAULT '127.0.0.1',
    bind_port    INTEGER NOT NULL,
    target_host  TEXT NOT NULL DEFAULT '127.0.0.1',
    target_port  INTEGER NOT NULL DEFAULT 0,
    auto_start   INTEGER NOT NULL DEFAULT 0,
    created_at   INTEGER NOT NULL,
    updated_at   INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_port_forward_rules_host
    ON port_forward_rules (host_id, created_at ASC);
