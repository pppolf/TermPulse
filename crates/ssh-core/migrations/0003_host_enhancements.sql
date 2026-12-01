-- 9. 主机配置增强字段（启动命令、环境色标、意外断线自动重连）
-- SQLite 不支持 ALTER TABLE ... ADD COLUMN IF NOT EXISTS，运行时由
-- Database::ensure_host_enhancement_columns() 通过 PRAGMA table_info(hosts) 按需幂等执行：
ALTER TABLE hosts ADD COLUMN startup_command TEXT NOT NULL DEFAULT '';
ALTER TABLE hosts ADD COLUMN env_color TEXT NOT NULL DEFAULT '';
ALTER TABLE hosts ADD COLUMN auto_reconnect INTEGER NOT NULL DEFAULT 0;
