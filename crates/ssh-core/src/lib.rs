pub mod ai;
pub mod config_import;
pub mod crypto;
pub mod db;
pub mod error;
pub mod history;
pub mod secret;
pub mod sftp;
pub mod ssh;
pub mod telemetry;

pub const INIT_MIGRATION_SQL: &str = include_str!("../migrations/0001_init.sql");
pub const PORT_FORWARDS_MIGRATION_SQL: &str = include_str!("../migrations/0002_port_forwards.sql");
pub const HOST_ENHANCEMENTS_MIGRATION_SQL: &str =
    include_str!("../migrations/0003_host_enhancements.sql");

/// Returns the version of the platform-independent SSH core library.
pub fn core_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_version_is_non_empty() {
        assert!(!core_version().is_empty());
    }

    #[test]
    fn migration_sql_contains_core_tables() {
        for table in [
            "host_groups",
            "credentials",
            "hosts",
            "known_hosts",
            "snippets",
            "command_history",
            "app_settings",
        ] {
            assert!(
                INIT_MIGRATION_SQL.contains(table),
                "missing table definition: {table}"
            );
        }
    }
}
