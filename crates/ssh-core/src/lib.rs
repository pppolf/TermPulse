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

fn is_posix_c_locale(val: &str) -> bool {
    let trimmed = val.trim();
    trimmed.eq_ignore_ascii_case("C")
        || trimmed.eq_ignore_ascii_case("POSIX")
        || trimmed.to_ascii_uppercase().starts_with("C.")
        || trimmed.to_ascii_uppercase().starts_with("POSIX.")
}

fn non_empty_env<F: Fn(&str) -> Option<String>>(get_env: &F, key: &str) -> Option<String> {
    get_env(key)
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Resolves the system locale from POSIX / GNU gettext environment variables
/// (`LC_ALL`, `LANGUAGE`, `LC_MESSAGES`, `LANG`) so Linux builds (such as
/// AppImages) reliably honor `LANG` / `LC_*` even when WebKitGTK does not
/// reflect them in `navigator.language`.
pub fn detect_system_locale_from<F: Fn(&str) -> Option<String>>(get_env: F) -> Option<String> {
    if let Some(lc_all) = non_empty_env(&get_env, "LC_ALL") {
        return Some(lc_all);
    }

    let base_locale =
        non_empty_env(&get_env, "LC_MESSAGES").or_else(|| non_empty_env(&get_env, "LANG"));

    let base_is_posix = base_locale
        .as_deref()
        .map(is_posix_c_locale)
        .unwrap_or(false);

    if !base_is_posix {
        if let Some(language) = non_empty_env(&get_env, "LANGUAGE") {
            if let Some(first) = language
                .split(':')
                .map(str::trim)
                .find(|entry| !entry.is_empty())
            {
                return Some(first.to_string());
            }
        }
    }

    base_locale
}

/// Reads the current process POSIX locale environment variables.
pub fn detect_system_locale() -> Option<String> {
    detect_system_locale_from(|key| std::env::var(key).ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn detect(pairs: &[(&str, &str)]) -> Option<String> {
        let map: HashMap<&str, &str> = pairs.iter().copied().collect();
        detect_system_locale_from(|k| map.get(k).map(|v| (*v).to_string()))
    }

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

    #[test]
    fn prefers_lc_all_over_everything() {
        assert_eq!(
            detect(&[
                ("LC_ALL", "en_US.UTF-8"),
                ("LANGUAGE", "zh_CN:en"),
                ("LC_MESSAGES", "zh_CN.UTF-8"),
                ("LANG", "zh_CN.UTF-8"),
            ]),
            Some("en_US.UTF-8".into())
        );
    }

    #[test]
    fn honors_language_list_unless_posix_c() {
        assert_eq!(
            detect(&[("LANGUAGE", "zh_CN:en_US"), ("LANG", "en_US.UTF-8")]),
            Some("zh_CN".into())
        );
        assert_eq!(
            detect(&[("LANGUAGE", "zh_CN:en_US"), ("LANG", "C.UTF-8")]),
            Some("C.UTF-8".into())
        );
        assert_eq!(
            detect(&[("LANGUAGE", "zh_CN:en_US"), ("LC_MESSAGES", "POSIX")]),
            Some("POSIX".into())
        );
    }

    #[test]
    fn falls_back_lc_messages_then_lang() {
        assert_eq!(
            detect(&[("LC_MESSAGES", "zh_CN.UTF-8"), ("LANG", "en_US.UTF-8")]),
            Some("zh_CN.UTF-8".into())
        );
        assert_eq!(
            detect(&[("LANG", "zh_CN.UTF-8")]),
            Some("zh_CN.UTF-8".into())
        );
        assert_eq!(detect(&[]), None);
    }
}
