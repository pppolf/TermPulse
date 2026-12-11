# Changelog

All notable changes to **TermPulse** are documented in this file.

## [Unreleased]

## [1.3.3] - 2026-12-11

Comprehensive security hardening release addressing SFTP download path traversal, authenticated v2 vault envelopes, hybrid credential storage consistency, updater downgrade protection, WebView CSP tightening, AI endpoint transport checks, and bilingual localized release notes.

### Security Hardening
- **SFTP Download Path Traversal Protection (`crates/ssh-core/src/sftp/`, `src-tauri/src/commands/sftp.rs`, `src/utils/sftpPath.ts`, `FilePanel.vue`)**: Blocked unsafe remote filenames (`.`, `..`, `/`, `\`, control characters, drive prefixes, Windows reserved device names, and local symlinks) across directory listings, recursive folder downloads (with canonical root containment plus depth/entry bounds), default download path sanitization, and frontend batch/folder downloads.
- **Authenticated v2 Encrypted Envelopes & Stronger Vault Passphrases (`crates/ssh-core/src/crypto/mod.rs`, `crates/ssh-core/src/secret/mod.rs`, `VaultUnlockModal.vue`)**: Upgraded newly written encrypted vaults and exported backup bundles to `version: 2` with explicit Argon2id parameters (`32 MiB`, `t=3`, `p=1`), parameter safety bounds, and full envelope metadata bound via AES-256-GCM AAD, while preserving full backward-compatible decryption for existing `version: 1` vaults and bundles. Raised minimum master passphrase length for newly created/updated vaults from 6 to 10 characters and added an inline passphrase strength indicator.
- **Hybrid Keyring & Vault Consistency (`crates/ssh-core/src/secret/mod.rs`, `SettingsModal.vue`)**: Fixed `HybridSecretStore::status()` reporting of `"hybrid-keyring-vault"` mode and exposed unlocked vault entry counts. Distinguished single-entry write failures (such as oversized RSA-4096 keys hitting OS credential limits) from full keyring unavailability, clearing stale duplicates across stores so updated secrets are never shadowed.
- **Updater Downgrade Protection & Tightened WebView CSP (`src-tauri/tauri.conf.json`, `src-tauri/tauri.ios.conf.json`)**: Explicitly enabled `requireSignedVersion: true` and `allowDowngrades: false` so desktop update versions are cryptographically bound to the Minisign signature's trusted comment. Removed external update origins from the desktop/Android WebView `connect-src` CSP (isolating the iOS fallback override in `tauri.ios.conf.json`).
- **AI Endpoint Plaintext HTTP Guard (`crates/ssh-core/src/ai/mod.rs`, `SettingsModal.vue`)**: Enforced `https://` for public AI API endpoints and rejected embedded URL credentials while continuing to allow `http://` for localhost and private LAN/mesh deployments (with an inline LAN plaintext warning in Settings).

### Updates & Download Portal
- **Locale-Aware Bilingual Release Notes (`UpdateModal.vue`, `src/utils/markdown.ts`, `CHANGELOG_zh.md`)**: In-app update dialogs now automatically display Simplified Chinese release notes for `zh-CN` clients and English release notes for `en` clients.
- **Portal Verification Metadata (`site/.well-known/security.txt`, `site/index.html`, `site/app.js`)**: Added RFC 9116 `security.txt` and published the official Minisign public key (`CA902DB7B4B54102`) alongside copyable SHA-256 and Minisign verification commands on the download portal.

## [1.3.2] - 2026-12-11

Live GPU monitoring for NVIDIA and AMD Linux servers/containers, plus safe Markdown rendering for in-app update release notes.

### Live GPU Telemetry & Update Dialog Improvements
- **Real-Time GPU Monitoring (`crates/ssh-core/src/telemetry/mod.rs`, `ServerMonitorPanel.vue`, `HostSidebar.vue`, `sparkline.ts`)**: Added rootless remote GPU telemetry probing via `nvidia-smi` (supporting CUDA Docker container `/usr/local/nvidia/bin/nvidia-smi`, 2-second timeout guard, and graceful `[N/A]` / `[Not Supported]` handling for MIG/vGPU) with automatic fallback to Linux `amdgpu` sysfs (`/sys/class/drm/card*/device/`). Renders adaptive single-GPU and multi-GPU cards with live utilization sparklines, VRAM progress bars, temperature/power status chips, one-click `nvidia-smi` / `rocm-smi` command fill, and a compact GPU indicator in the sidebar peek strip (hidden automatically on servers without GPUs).
- **Safe Markdown Rendering for Update Release Notes (`src/utils/markdown.ts`, `UpdateModal.vue`)**: Replaced the plain `<pre>` release-notes block in `UpdateModal` with a zero-dependency, XSS-safe Markdown renderer supporting headings, nested ordered/unordered lists, inline code, fenced code blocks, blockquotes, and links. Escapes all raw HTML, allowlists only `http://` / `https://` URLs, and routes clicked links through `openExternalUrl()` so external release links open cleanly in the OS browser across desktop and Android.

## [1.3.1] - 2026-12-10

New TermPulse terminal-pulse brand icon across desktop, mobile, download portal, and in-app UI, with upgrade icon-refresh fixes on Windows, Android, and web.

### Brand Icon Refresh & Upgrade Icon Synchronization
- **Lossless Vector Icon Set (`src-tauri/icons/`, `site/`, `public/`)**: Replaced the legacy green-bordered terminal icon with the new midnight-navy cyan-to-magenta `>_` heartbeat-pulse brand emblem across all desktop (`icon.ico`, `icon.icns`, PNGs, Windows Store logos), iOS (`AppIcon-*.png`), Android (legacy, round, adaptive foreground/background, Material You monochrome, and status-bar notification vector `ic_stat_termpulse.xml`), and web/download-portal (`logo.png`, `favicon.svg`, `favicon.png`, `apple-touch-icon.png`) targets.
- **Android APK Icon Overlay Sync (`mobile/android/apply-android-overlay.mjs`, `mobile/android/KeepAliveService.kt`)**: Added automatic syncing of `src-tauri/icons/android/` into the generated Android project (`src-tauri/gen/android/app/src/main/res/`) during CI builds, wired `android:roundIcon` and dark `#0D111A` adaptive background, and switched the foreground keep-alive notification to the monochrome `R.drawable.ic_stat_termpulse` vector so Android users immediately receive the updated launcher and status-bar icons on in-place APK upgrades.
- **Windows Shell Icon Cache Refresh (`src-tauri/windows/hooks.nsh`, `src-tauri/tauri.conf.json`)**: Added NSIS `NSIS_HOOK_POSTINSTALL` / `NSIS_HOOK_POSTUNINSTALL` hooks calling `shell32.dll::SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_FLUSH, ...)` so Windows Explorer, Desktop, Start Menu, and Taskbar shortcuts refresh the updated icon immediately after in-app auto-updates.
- **In-App Brand Mark & Portal Cache Busting (`src/components/common/BrandMark.vue`, `src/App.vue`, `MobileTopBar.vue`, `.github/workflows/deploy-site.yml`)**: Updated the desktop top bar, welcome screen, mobile top bar, and HTML favicon to render the new TermPulse SVG brand mark, and extended the download portal deployment workflow to version-stamp `favicon.svg`, `favicon.png`, `apple-touch-icon.png`, and `logo.png` for instant browser/CDN cache invalidation.

## [1.3.0] - 2026-12-09

Full English & Simplified Chinese internationalization (i18n), automatic system-locale initialization with English fallback for non-Chinese locales, and live language switching across desktop and mobile.

### Internationalization & Locale Initialization
- **Automatic System-Locale Detection (`crates/ssh-core/src/lib.rs`, `src-tauri/src/lib.rs`, `src/i18n/locale.ts`)**: Added POSIX / GNU gettext environment-variable locale detection (`LC_ALL` → `LANGUAGE` unless `C`/`POSIX` → `LC_MESSAGES` → `LANG`) via `app_platform_info.systemLocale`, combined with `navigator.languages` / `navigator.language` and pre-paint `<html lang>` resolution in `index.html`. Defaults to **English (`en`)** on non-Chinese locales (including `C` / `POSIX`, `en_*`, and other languages) while automatically keeping **Simplified Chinese (`zh-CN`)** on Chinese locales.
- **Instant, Persisted Language Switching (`src/i18n/`, `SettingsModal.vue`, `App.vue`, `MobileSessionSheet.vue`)**: Added `Follow System` / `English` / `简体中文` selection in **Settings → Appearance & Language**, a one-click `EN / 中文` switcher in the desktop top bar, language commands in the **Command Palette (`Ctrl/Cmd+K`)**, and a mobile quick-toggle in `MobileSessionSheet`. Preferences persist in `localStorage` and apply reactively without reloading or interrupting live SSH/SFTP sessions.
- **Full Bilingual UI, Completion & Bundle Metadata (`src/i18n/messages/en.ts`, `zh-CN.ts`, `tauri.conf.json`)**: Localized all frontend stores, APIs, composables, command-completion specs/tags, host/monitor/settings/vault/updater modals, terminal/SFTP/editor/mobile components, and runtime error/progress messages in Rust. Updated Linux AppImage/bundle descriptions to English, ordered Windows NSIS languages as `["English", "SimpChinese"]`, and added unit tests covering locale normalization, POSIX env precedence, and strict English/Chinese catalog parity (`src/i18n/i18n.spec.ts`).

## [1.2.2] - 2026-12-03

Persistent Android release signing, pre-install APK certificate compatibility verification, and one-time upgrade migration guidance.

### Android Release Signing & Upgrade Reliability
- **Strict Persistent Android Signing in CI (`.github/workflows/release-desktop.yml`, `.github/workflows/build-mobile.yml`)**: Removed the silent ephemeral-keystore fallback from official tag releases and `publish_tag` runs, added pre-build keystore/alias verification and optional `ANDROID_CERT_SHA256` certificate fingerprint pinning, passed signing passwords via `env:`, and verified `apksigner verify --verbose --print-certs` output against the configured release certificate.
- **Pre-Install APK Signature Compatibility Check (`mobile/android/AndroidUpdater.kt`, `src/stores/updater.ts`, `UpdateModal.vue`)**: Compares the downloaded APK's signing certificate (supporting APK Signature Scheme v3 rotation lineage) against the currently installed TermPulse package before invoking Android `PackageInstaller`, surfacing guided backup-and-reinstall instructions with a direct browser-download action on `signature_mismatch` instead of failing silently in the system installer.
- **One-Time Migration Guidance (`site/index.html`, `README.md`, `release-desktop.yml`)**: Documented the one-time encrypted-bundle export/uninstall/reinstall flow for Android users upgrading from `v1.2.1` or earlier to persistent-signed `v1.2.2+` builds.

## [1.2.1] - 2026-12-01

Port-forwarding diagnostics, error hints, save-and-start reliability, and macOS first-launch onboarding improvements.

### Port Forwarding & Diagnostics
- **Per-Tunnel Connection Failure Diagnostics (`crates/ssh-core/src/ssh/forward.rs`, `PortForwardsModal.vue`)**: Track `failedConnections` and `lastError` on active Local (`-L`), Remote (`-R`), and Dynamic SOCKS5 (`-D`) tunnels instead of silently dropping failed `direct-tcpip` / local target connections, logging `tracing::warn!` and displaying failure counts & recent error banners directly inside each active tunnel card (automatically cleared on the next successful connection).
- **Actionable Forward Error Hints (`src/api/forwards.ts`, `PortForwardsModal.vue`)**: Surface targeted guidance for common SSH forwarding failures (remote port rejection & `-R` vs `-L` direction hints, local port bind conflicts, `AdministrativelyProhibited` / `PermitOpen` mismatches, and `ConnectFailed`).
- **Save-and-Start Partial Failure Handling (`PortForwardsModal.vue`)**: Refresh the Saved Rules list and keep the form bound to the newly saved rule ID when persistence succeeds but tunnel startup fails, preventing hidden saved rules or duplicate rule creation on retry, and dynamically adjusting the edit submit label (`保存并启动` vs `保存并重启隧道`).

### Docs & Download Portal
- **macOS First-Launch Guide (`README.md`, `site/`, `.github/workflows/release-desktop.yml`)**: Added step-by-step Gatekeeper quarantine removal (`xattr -cr`), troubleshooting collapse panel, and one-click copy buttons across README, GitHub Releases notes, and the download portal.

## [1.2.0] - 2026-12-01

Major productivity, shell integration, optional AI draft, server monitoring, SFTP, host management, and security hardening release for **Windows**, **macOS (Apple Silicon & Intel)**, **Linux**, and **Android**.

### Shell Integration, AI Draft & Completion
- **Remote Shell Integration (OSC 133 / OSC 633) & Ghost Text (`shellIntegration.ts`, `TerminalView.vue`, `CommandBar.vue`)**: Native parsing of FinalTerm/iTerm2/Warp OSC 133 (`A`/`B`/`C`/`D;exitCode`) and VS Code OSC 633 (`E` command line, `P;Cwd=`) markers, last-command exit-code badge in Command Bar (click failed exit codes to refill command), inline Ghost Text mirror overlay (`ArrowRight` accepts into draft without auto-executing), and one-click Bash/Zsh integration snippet copy in Settings.
- **Optional AI Natural-Language Command Draft (`# <prompt>`)**: Pure-Rust prompt/payload/static-risk engine (`crates/ssh-core/src/ai/mod.rs`) and desktop-only OpenAI-compatible client (`src-tauri/src/commands/ai.rs` using `rustls` + `ring`, zero impact on Android/iOS builds). API keys are stored exclusively in Rust `SecretStore` (`ai:api_key`) with zero plaintext in SQLite or JS; generated commands only populate the Command Bar draft with explanation and static Low/Medium/High risk badge for manual review.
- **Expanded Built-In Completion Specs (22 → 44 Tools)**: Added declarative subcommand/flag definitions for `pm2`, `supervisorctl`, `apt`, `dnf`, `ufw`, `firewall-cmd`, `iptables`, `helm`, `mysql`, `psql`, `redis-cli`, `crontab`, `certbot`, `screen`, `cargo`, `pnpm`, `python3`, `du`, `lsof`, `ip`, `dig`, and `df`.

### Terminal, `tmux`, Monitor, SFTP & Host Enhancements
- **Remote `tmux` Auto-Detection & Recovery (`crates/ssh-core/src/ssh/tmux.rs`, `TmuxBanner.vue`)**: Probes existing `tmux` sessions over an isolated SSH `exec` channel after connect and displays a dismissible top banner for one-click safe `attach` (blocked while inside Alternate Screen apps).
- **Per-Host Enhancements (`0003_host_enhancements.sql`)**: Added idempotent SQLite columns (`startup_command`, `env_color`, `auto_reconnect`) with backwards-compatible encrypted bundle defaults; visual environment tags (`PROD` red guard / `STAGING` / `DEV` / `TEST`) across host sidebar, Command Palette, split pane headers, workspace tab strip, and topbar breadcrumb; single-line startup command execution on connect; and exponential-backoff automatic reconnect (`2s → 4s → 8s`, max 3 attempts) on unexpected disconnects while preserving command drafts and skipping manual exits or auth/host-key failures.
- **Desktop Efficiency & Safety**: Added global **Command Palette (`Ctrl/Cmd+K`)** (`CommandPaletteModal.vue`), clickable terminal **WebLinks** (`@xterm/addon-web-links` + `open_external_url`), live terminal **font zoom** (`Ctrl/Cmd+=/−/0`), and desktop **close confirmation guard** when active SSH sessions or SFTP transfers are running.
- **SFTP Workspace Upgrades (`FilePanel.vue`, `crates/ssh-core/src/sftp/`)**: Added symlink target (`→ target`) resolution, modification time column, sortable column headers (`Intl.Collator`, directory-first, `aria-sort`), and per-host persisted directory bookmarks popover.
- **Live Server Monitor Sparklines, Docker & macOS/BSD (`crates/ssh-core/src/telemetry/mod.rs`, `ServerMonitorPanel.vue`)**: Added real-time SVG trend sparklines (CPU / Memory / Network), running Docker container discovery with safe one-click `docker logs -f` fill, and native Darwin (macOS) / FreeBSD telemetry probes.

### Security & Stability Fixes
- **Preserve Proxy Config & Secrets on Credential Remember**: Fixed `AuthPromptModal` credential updates (`buildHostCredentialUpdatePayload` & `Option<Option<String>>` in `host_upsert`) so remembering a password/key no longer wipes existing `proxy_json` or proxy passwords.
- **Android Foreground `KeepAliveService` Lifecycle**: Wired native Android foreground service start/stop from active SSH session count with Android 13+ `POST_NOTIFICATIONS` request, Android 15 `onTimeout` handling, and `onDestroy` cleanup.
- **Telemetry Polling Visibility Pause**: Automatically suspends server telemetry polling whenever the sidebar is hidden, switched to Hosts view, or the app window is backgrounded.
- **Strict Desktop CSP, Vault Auto-Lock & Release CI Warnings**: Enabled strict Tauri CSP in `tauri.conf.json`, added configurable fallback Vault idle auto-lock (default 15 minutes, `vaultAutoLockMinutes`), and surfaced explicit `::warning::` notices in Android CI when release keystore secrets are not configured.

## [1.1.2] - 2026-12-01

Android in-app APK auto-updater release.

### Android Auto-Updater
- **Native Android APK Updater (`mobile/android/AndroidUpdater.kt`)**: Fetches `downloads.json` from the cloud mirror (with `latest.json` release-note enrichment and GitHub Releases API fallback) on a background thread, streams the ARM64 APK over allowlisted HTTPS endpoints with live download progress, verifies **SHA-256** checksums before installation, requests `REQUEST_INSTALL_PACKAGES` permission cleanly (auto-resuming installation on return from Android settings), and launches Android's PackageInstaller via `FileProvider`.
- **Cross-Platform Updater Store & UI (`updater.ts`, `UpdateModal.vue`, `SettingsModal.vue`, `MobileTopBar.vue`)**: Routes mobile update checks away from the desktop-only `tauri-plugin-updater` plugin (fixing `Command plugin:updater|check not allowed by ACL` on Android), adds mobile update badge in `MobileTopBar`, and displays APK size, SHA-256 verification status, permission guidance, re-launch installer action, and browser download fallback in `UpdateModal`.

## [1.1.1] - 2026-12-01

Android mobile layout adaptation & native WebView edge-to-edge fix release (plus signed ARM64 APK bundled with full desktop builds).

### Android & Mobile Fixes
- **Native Safe-Area, IME Keyboard & Text-Zoom Handling (`mobile/android/MainActivity.kt`)**: Overlaid custom `MainActivity` that pads the WebView container by real Android `WindowInsetsCompat` (status bar, gesture/navigation bar, display cutouts, and soft keyboard IME), pins WebView `textZoom = 100` to prevent system font-size scaling from clipping fixed controls, syncs system bar appearance/background with Dark/Light themes, and exposes `TermPulseNative` keyboard events to `useMobileViewport.ts` (with R8 keep rules via `apply-android-overlay.mjs`).
- **Phone Landscape Mode Support**: Updated mobile viewport detection and global modal/navigation styles with `(pointer: coarse) and (max-height: 540px)` so Android phones rotated to landscape stay in compact mobile layout instead of collapsing into the desktop multi-pane layout.
- **Global CSS Cascade & Responsive Primitives (`components.css`)**: Reordered mobile modal and coarse-pointer `@media` overrides after base rules so phone padding/wrapping and 44px touch menu targets take effect; prevented `.segmented` radio groups and `.callout`/`.err-msg` long paths from overflowing dialogs.
- **SFTP, Remote Code Editor & Server Monitor**: Converted `RemoteFileEditorModal` into a full-screen mobile sheet with a 2-row header and compact touch-friendly CodeMirror search bar; compacted `FilePanel` toolbar/rows, auto-scrolled deep breadcrumbs, and fixed long-filename inline form overflow; aligned `TransferQueuePanel` badges and buttons cleanly on narrow phones; moved `ServerMonitorPanel` touch service actions inline so they no longer cover service names/PIDs; enabled full wrapping in `HostSidebar`.
- **Mobile Bars, Terminal & All Modals**: Hardened `MobileTopBar` against 320px badge/button crowding, enabled auto-growing draft input in `CommandBar`, refined `TuiCompletionMenu` and `TerminalView` search/toast/paste confirmation on narrow phones, and fixed narrow-screen grids/wrapping/sticky footers across `QuickConnectModal`, `CredentialsModal`, `HostEditorModal`, `PortForwardsModal`, `HostKeyModal`, `ImportExportModal`, `KnownHostsModal`, `SnippetsHistoryModal`, `SettingsModal`, `AuthPromptModal`, `KbdInteractiveModal`, `ChmodModal`, `ConflictModal`, `VaultUnlockModal`, `UpdateModal`, and `ContextMenu`.

## [1.1.0] - 2026-12-01

Major desktop productivity & security release for **Windows**, **macOS (Apple Silicon & Intel)**, and **Linux**.

### Security & Authentication
- **Interactive 2FA / Keyboard-Interactive (PAM / OTP) Support**: Added `AuthPrompter` in `crates/ssh-core`, multi-round RFC 4256 `keyboard-interactive` handling (including partial-success 2FA after publickey / SSH Agent / password authentication), `session_auth_reply` IPC command, `KbdInteractiveModal`, and explicit `keyboard_interactive` credential support.
- **Master-Passphrase Protected Fallback Vault**: Upgraded `HybridSecretStore` with OS Keyring availability probing and `ManagedVaultSecretStore` (Argon2id + AES-256-GCM). Headless/no-keyring environments now require a user-chosen master passphrase (`VaultUnlockModal`, lock/unlock/rotate passphrase, plus automatic legacy `vault.enc` migration).
- **Known Hosts Manager (`known_hosts`)**: Added `known_hosts_list` / `known_hosts_delete` / `known_hosts_clear` commands and `KnownHostsModal` in Settings to inspect, copy SHA256 fingerprints, and remove stale host keys.

### Desktop Productivity & SFTP
- **SFTP Large-File Resume, Multi-Select Batch Operations & CodeMirror 6 Remote Editor**:
  - Added deterministic fingerprint-anchored `.part` resumable single-file uploads and downloads (`upload_file_resumable` / `download_file_resumable` with `AsyncSeek`, `sftp_pause_transfer`, `sftp_discard_partial`), preserving partial chunks on pause/network drop while strictly deleting `.part` on explicit cancel; upgraded `TransferQueuePanel` with Pause / Resume / Discard Partial controls and accurate incremental resume throughput.
  - Added multi-select checkboxes (`Shift+Click` range, `Ctrl+A` / `Esc`), contextual batch toolbar, and batch context menu in `FilePanel` for batch download to a chosen folder, batch `chmod` (`ChmodModal`), and confirmed batch delete.
  - Upgraded `RemoteFileEditorModal` with lazy-loaded **CodeMirror 6** (`CodeMirrorSurface` + dynamic per-language chunks covering Shell, Nginx, Dockerfile, YAML, JSON, TOML, INI/systemd/`.env`, JS/TS, Python, Rust, Go, SQL, HTML, CSS, XML, Markdown, and Diff), built-in Find & Replace (`Ctrl+F`), code folding, bracket matching, and synchronized Dark/Light syntax themes.
- **SSH Port Forwarding Manager (`-L` / `-R` / `-D`) & SOCKS5/HTTP Proxy Tunneling**: Added zero-dependency RFC 1928/1929 SOCKS5 & HTTP `CONNECT` proxy transport (`crates/ssh-core/src/ssh/proxy.rs`, storing proxy passwords exclusively in `SecretStore` under `proxy:{host_id}`), full Local/Remote/Dynamic SOCKS5 port-forwarding engine (`crates/ssh-core/src/ssh/forward.rs`) with live connection/byte metrics and automatic cleanup on disconnect, SQLite migration `0002_port_forwards.sql` (`port_forward_rules` with `auto_start` and encrypted bundle backup), Host Editor proxy settings + sidebar `代理` badge, and `PortForwardsModal` accessible from the session toolbar, terminal context menu, and host sidebar.
- **Terminal Split Panes & Multi-Pane Broadcast Input**: Added recursive binary-tree split workspaces (`SplitWorkspace` + `paneTree.ts`, up to 8 panes per workspace) with flat-mounted xterm instances for zero scrollback loss on split/close/zoom, draggable & keyboard-accessible splitters, `Alt+Arrow` geometric pane navigation, `Ctrl/Cmd+Shift+D/E/B/Z` shortcuts, sidebar host right-click split open, and safe Broadcast Input that automatically protects non-focused Alternate Screen (`vim`/`top`) panes.
- **Core Module Refactoring**: Split `crates/ssh-core/src/sftp/` into `mod.rs`/`meta.rs`/`transfer.rs`/`editor.rs`, extracted `TransferQueuePanel.vue` & `sftpFormat.ts` from `FilePanel.vue`, and extracted `useSessionManager.ts` from `App.vue`.
- **In-App Context Menus (Terminal & SFTP)**: Built accessible native Popover + `focusgroup` `ContextMenu` component for both Terminal (Copy, Paste with multiline guard, Select All, Search, Clear, Export Session Log) and SFTP File Panel (Open/Edit, Download, Copy Path, Insert into Command Bar, Change Permissions, Rename, Delete, Refresh, New File/Dir, Upload).
- **SFTP Permission Editor (`chmod`)**: Added `sftp_chmod` backend command and `ChmodModal` with synchronized Owner/Group/Other `rwx` matrix, octal input, symbolic preview, and common presets.
- **Terminal Clipboard Preferences & Session Log Export**: Added `Ctrl+Shift+C` / `Ctrl+Shift+V` shortcuts on Windows/Linux, optional Copy-on-Select and Right-Click Copy/Paste preferences in Settings, and native `.log` scrollback export.
- **Enhanced `~/.ssh/config` Importer**: Added `ProxyJump` parsing (automatically linking imported jump hosts to `jump_host_id`) and recursive `Include` glob expansion with cycle protection.

## [1.0.0] - 2026-12-01

First official open-source desktop release for **Windows**, **macOS (Apple Silicon & Intel)**, and **Linux**.

### Highlights

- **High-Performance Multi-Tab SSH Terminal**
  - Powered by Rust (`russh` / `tokio`) and `@xterm/xterm 6` with on-demand WebGL acceleration, Unicode 11, search (`Ctrl/Cmd+F`), 5 terminal themes, and Linear/Warp-inspired Dark / Light / System UI themes.
  - Protocol-level output backpressure and decoupled write queue keeping `Ctrl+C` responsive (< 1s) even under heavy log floods.
  - Multi-line paste safety dialog and Alternate Screen (`vim` / `top` / `htop`) protection.
- **Agent-TUI Intelligent Command Completion**
  - Unified monospace TUI completion dropdown both **inline at the terminal cursor** and in the **keyboard-first Command Bar** (`↑↓` select, `Tab` complete without auto-executing, `Esc` dismiss; silent on password/OTP prompts).
  - Combines 22 built-in declarative CLI rule specs (+ custom JSON specs), frequency/recency-ranked sanitized command history (Rust in-memory index), reusable snippets (`{{var}}` tabstops), and live SFTP path completion.
- **Live Server Telemetry & Background Service Monitor**
  - Real-time sidebar panel over an isolated SSH `exec` channel (zero PTY interference): CPU% (`/proc/stat` delta), Load Avg, Memory/Swap, per-mount Disk usage, Network Rx/Tx throughput, OS/uptime, and one-click copyable IP.
  - Auto-discovers running services (`systemd` → OpenRC → `ps` fallback) with instant search and safe one-click fill (`systemctl status` / `journalctl` / `ps`) into the Command Bar.
- **High-Speed Dual-Channel SFTP & Online Remote File Editor**
  - Dedicated `SFTP-Meta` and `SFTP-Transfer` channels inside one SSH connection so large transfers never stall path completion.
  - 6-way concurrent recursive directory upload/download with aggregate byte/file progress, drag-and-drop, atomic `.part` + `posix-rename@openssh.com` overwrites, resizable/maximizable file workspace, and automatic 3-tier passive terminal CWD sync (OSC 7 / OSC 0-2 title / prompt fallback).
  - Built-in online text file editor (`Ctrl/Cmd+S` atomic save & upload with POSIX mode preservation, line numbers, word wrap, font size controls, and binary/2 MiB safety guards).
- **Zero-Plaintext Security & Multi-Hop ProxyJump**
  - Strict TOFU + host-key-change hard block before credentials are ever sent.
  - OS-native secure storage (Windows Credential Manager, macOS Keychain, Linux Secret Service) with Argon2id + AES-256-GCM encrypted fallback vault (`vault.enc`) and `Zeroizing` memory wiping.
  - Password, Keyboard-Interactive, Private Key (Ed25519 / ECDSA / RSA), local SSH Agent, connect-time auth modal, `~/.ssh/config` import, encrypted backup bundles, and up to 5-hop chained `ProxyJump`.
- **Signed Cloud Auto-Updater**
  - Built-in `tauri-plugin-updater` + `tauri-plugin-process` with Minisign signature verification, dual endpoints (Cloud Mirror primary + GitHub Releases fallback), silent startup check, release-notes update dialog, download progress bar, and one-click install & restart.
