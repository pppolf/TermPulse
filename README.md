<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="TermPulse Logo" width="88" height="88" />

# TermPulse

**Open-source cross-platform SSH terminal · Live server telemetry · Agent-TUI smart completion · High-speed SFTP workspace**

*Built with Tauri 2 + Vue 3 + Rust (`russh` / `russh-sftp` / `rusqlite`) — a fast, native desktop & mobile SSH workbench for developers and operators.*

**English** | [简体中文](README_zh.md)

[![Release](https://img.shields.io/github/v/release/pppolf/TermPulse?style=flat-square&color=2563eb)](https://github.com/pppolf/TermPulse/releases/latest)
[![Desktop CI](https://img.shields.io/github/actions/workflow/status/pppolf/TermPulse/ci-desktop.yml?branch=main&style=flat-square&label=Desktop%20CI)](https://github.com/pppolf/TermPulse/actions/workflows/ci-desktop.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-22c55e.svg?style=flat-square)](LICENSE)
[![Platforms](https://img.shields.io/badge/Platforms-Windows%20%7C%20macOS%20%7C%20Linux%20%7C%20Android-64748b?style=flat-square)](#installation--downloads)
[![Tauri 2](https://img.shields.io/badge/Tauri-2.x-24c8db?style=flat-square&logo=tauri&logoColor=white)](https://v2.tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-russh%20%2B%20tokio-dea584?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)

</div>

---

## Why TermPulse?

Managing remote Linux servers daily often means juggling separate SSH terminals, SFTP clients, server monitors, and local editors. **TermPulse** brings these high-frequency workflows together into a single lightweight, zero-plaintext-credential native app:

- **Agent-TUI smart completion as you type**: Whether typing directly in the terminal or in the bottom Command Bar, a crisp monospace TUI popup suggests rules, remote paths, history, and snippets — with **completion strictly decoupled from execution** (never auto-sends Enter).
- **Live server pulse on connect**: An isolated SSH `exec` channel streams CPU, memory, disk, network throughput, Docker containers, and background services in the sidebar with zero interference to your interactive PTY.
- **Dual-channel SFTP + auto CWD sync + inline editor**: Run `cd` in the terminal and the file panel follows automatically; upload/download large directories with 6-way concurrency; click any remote text file to edit inline and atomically overwrite on save.
- **Bilingual UI (English & Simplified Chinese)**: Automatically follows your system locale (`LC_ALL` / `LANGUAGE` / `LC_MESSAGES` / `LANG` + WebView locale), defaulting to **English** outside Chinese locales and supporting instant live switching without disconnecting active sessions.
- **Built-in signed auto-updater**: Minisign signature verification with primary cloud mirror + GitHub Releases fallback for one-click updates.

---

## Key Features

### 1. Multi-Tab, Split-Pane & Broadcast SSH Terminal
- **Native-feeling UI & themes**: Instant **Dark / Light / System** appearance switching, bundled `Inter Variable` & `JetBrains Mono Variable` fonts, `@lucide/vue` icons, **English / Simplified Chinese** live switching, and 5 terminal palettes (Slate / Dracula / Nord / One Dark / Solarized Light).
- **Split panes & safe Broadcast Input**: Recursive binary-tree horizontal/vertical splits (up to 8 panes per workspace, draggable & keyboard-accessible dividers, pane zoom, geometric `Alt+Arrow` focus navigation, zero scrollback loss on split/close/zoom) and **Broadcast Input** that automatically skips non-focused panes running full-screen Alternate Screen apps (`vim`/`top`). Includes an in-app context menu, copy-on-select / right-click-paste options, and `.log` session export.
- **Smooth rendering & productivity**: Powered by `@xterm/xterm 6` + `Fit` + `Unicode11` + clickable `WebLinks` (`Ctrl/Cmd+Click`), in-terminal search (`Ctrl/Cmd+F`), live font zoom (`Ctrl/Cmd+=/−/0`), global **Command Palette (`Ctrl/Cmd+K`)**, and on-demand **WebGL GPU acceleration** (active pane only, automatic DOM fallback). Rust-side 16ms/32KB output coalescing + 256KB/64KB backpressure and a decoupled write queue keep `Ctrl+C` responsive (`< 1s`) even under heavy log floods.
- **Remote `tmux` auto-detection & recovery**: Probes active/detached `tmux` sessions over an isolated `exec` channel after connect and shows a lightweight top banner for one-click safe `attach` (locked when inside full-screen apps).
- **Per-host guardrails**: Configurable environment color tags (`PROD` red guard / `STAGING` / `DEV` / `TEST`) across sidebar, tab strip, split pane headers, and topbar; single-line startup command on connect; exponential-backoff auto-reconnect (`2s → 4s → 8s`, up to 3 attempts, preserving command drafts); multiline paste confirmation dialog; Alternate Screen insertion lock; and desktop window close confirmation while sessions or transfers are active.

### 2. Agent-TUI Smart Completion, Shell Integration & Optional AI Drafts
- **Unified dropdown & inline Ghost Text**:
  - **Cursor-anchored terminal popup**: Pops up near the cursor while typing directly in the terminal (auto-flips above near the bottom edge and stays silent on `password:` / `passphrase` / `OTP` prompts).
  - **Keyboard-first Command Bar**: Supports `↑↓` select, `Tab` complete, `→` accept Ghost Text, `Enter` insert-only (never auto-runs unless explicitly enabled with `Ctrl/Cmd+Enter`), `Esc` dismiss, cross-browser IME guard, and one-click multiline-to-single-line conversion.
- **Remote Shell Integration (OSC 133 / OSC 633)**: Parses prompt boundaries, CWD, and command exit codes natively; displays a clickable last-command exit-code badge in the Command Bar to refill failed commands, with one-click Bash/Zsh integration snippets in Settings.
- **Optional AI natural-language drafts (`# <prompt>`)**: Works with OpenAI, DeepSeek, local Ollama, or any OpenAI-compatible endpoint. API keys are stored exclusively in Rust `SecretStore` (zero plaintext in SQLite or JS). Generated commands include an explanation and static Low/Medium/High risk badge and **only populate the draft for manual review — never auto-executed**.
- **Four-source merged suggestions**:
  - `[Rule]` **44 built-in** declarative CLI specs (Docker, Kubernetes, Helm, systemd, pm2, databases, firewalls, network diagnostics, etc.) plus custom JSON specs in Settings;
  - `[Path]` Live remote SFTP path completion for both absolute and relative paths;
  - `[History]` Frequency/recency-ranked Rust in-memory index (10k entries P95 `< 100ms`, automatically filtering secrets and leading-space commands);
  - `[Snippet]` Reusable command templates with `{{var}}` Tab placeholder jumps.

### 3. Live Server Telemetry Sidebar
- Lightweight polling over an isolated SSH `exec` channel (4s timeout, zero PTY interference; automatically pauses when the sidebar is hidden or the app is backgrounded):
  - **Cross-OS probes**: Native support for Linux, macOS (Darwin), and FreeBSD;
  - **Host overview & sparklines**: Hostname, one-click copyable IP, OS distro, CPU cores, uptime, and real-time SVG **trend sparklines** for CPU, memory, and network throughput;
  - **Background services & Docker containers**: Auto-detects `systemd` → Alpine OpenRC → `ps` fallback alongside running **Docker containers**, with one-click safe insertion of `docker logs -f`, `systemctl status`, or `journalctl` commands into the Command Bar.

### 4. Dual-Channel SFTP, Resumable Transfers & CodeMirror 6 Remote Editor
- **Dual-channel isolation & concurrent directory transfers**: Separates `SFTP-Meta` (browsing & path completion) from `SFTP-Transfer` (256 KiB chunks, 16-in-flight pipeline) inside a single SSH connection, supporting drag-and-drop and **6-way concurrent recursive uploads/downloads** without stalling completion.
- **Pause/resume & atomic overwrite protection**: Single-file uploads/downloads support pause and resume via deterministic source-fingerprint `.part` files; explicit cancel immediately removes `.part` files without touching the destination. Overwrites use `posix-rename@openssh.com` for atomic replacement while preserving POSIX permissions.
- **Directory productivity**: Displays **symlink targets (`→ target`)**, modification times, multi-column sorting (Name / Type / Size / Modified, folders first), **per-host persisted directory bookmarks**, multi-select batch download/chmod/delete, and a visual `rwx` + octal `chmod` editor.
- **Automatic terminal CWD sync**: Passive 3-tier directory detection (OSC 7 / OSC 633 → OSC 0/2 title → shell prompt fallback) keeps the file panel synchronized whenever you `cd` in the terminal.
- **CodeMirror 6 remote code editor**: Lazy-loaded per-language grammar chunks covering 19 modes (Shell, Nginx, Dockerfile, YAML, JSON, TOML, INI/systemd/`.env`, JS/TS, Python, Rust, Go, SQL, HTML, CSS, XML, Markdown, Diff, Plain Text), with `Ctrl/Cmd+F` Find & Replace, code folding, bracket matching, synced Dark/Light syntax themes, and `Ctrl/Cmd+S` atomic save & upload.
- **Adjustable workspace**: Drag the splitter (`180px` – `78%`) or double-click/toggle maximize.

### 5. Zero-Plaintext Security, Port Forwarding & Proxy Tunneling
- **TOFU + host-key change hard block + `known_hosts` manager**: Displays server SHA256 fingerprints before sending credentials on first connect, hard-blocks authentication if a host key changes, and provides search/copy/remove management in Settings.
- **Zero-plaintext storage, strict CSP & auto-locking fallback vault**: Passwords, private key PEMs, passphrases, proxy credentials, and AI API keys live exclusively in native OS secure storage (Windows Credential Manager / macOS Keychain / Linux Secret Service). On headless/no-keyring systems, TermPulse automatically uses a master-passphrase-protected **Argon2id + AES-256-GCM** encrypted vault (`vault.enc`) with configurable idle auto-lock (default 15 minutes) and `Zeroizing` memory wipes. Desktop release builds enforce a strict Tauri CSP.
- **Comprehensive authentication (including 2FA)**: Password, multi-round RFC 4256 `keyboard-interactive` / 2FA (OTP / PAM / partial-success), private keys (Ed25519 / ECDSA / RSA), local SSH Agent, connect-time prompts, `~/.ssh/config` import (with `ProxyJump` linking and recursive `Include` expansion), and encrypted backup bundles.
- **SSH Port Forwarding (`-L` / `-R` / `-D`)**: Visual manager for Local, Remote, and Dynamic SOCKS5 tunnels with live connection/byte metrics, error diagnostics & hints, per-host saved rules, auto-start on connect, and automatic cleanup on disconnect.
- **Multi-hop `ProxyJump` & SOCKS5/HTTP proxies**: Up to 5-hop chained bastions (cycle-checked, hop-by-hop host-key verified) and direct SSH / first-hop tunneling through SOCKS5 or HTTP `CONNECT` proxies.

---

## Installation & Downloads

- **GitHub Releases**: [https://github.com/pppolf/TermPulse/releases/latest](https://github.com/pppolf/TermPulse/releases/latest)
- **Official Cloud Mirror (fast in mainland China)**: [https://termpulse.yanghyy.com](https://termpulse.yanghyy.com) (alt: [https://yanghyy.com/termpulse/](https://yanghyy.com/termpulse/))

| Platform | Recommended Package | In-App Auto-Update |
| --- | --- | --- |
| **Windows (x64)** | `TermPulse_*_x64-setup.exe` (NSIS) / `.msi` | ✅ |
| **macOS (Apple Silicon)** | `TermPulse_*_aarch64.dmg` | ✅ |
| **macOS (Intel)** | `TermPulse_*_x64.dmg` | ✅ |
| **Linux (x64)** | `TermPulse_*_amd64.AppImage` / `.deb` | ✅ (AppImage) |
| **Android (ARM64)** | `TermPulse_*_android_arm64.apk` (Android 10+) | ✅ (in-app APK + SHA-256 check) |

### Linux AppImage Usage & Locale Support
```bash
chmod +x TermPulse_*_amd64.AppImage
./TermPulse_*_amd64.AppImage
```
TermPulse automatically picks its UI language from `LC_ALL` / `LANGUAGE` / `LC_MESSAGES` / `LANG` (defaulting to **English** on non-Chinese locales and **Simplified Chinese** on Chinese locales), and lets you switch languages live from the top bar, Settings, or Command Palette (`Ctrl+K`).

### macOS First-Launch Guide

Because open-source community builds are not notarized with a paid Apple Developer certificate yet, macOS Gatekeeper may show **"TermPulse is damaged and can't be opened"** or **"cannot be verified"** on first launch. Run the following once:

1. **Drag to Applications**: Open the `.dmg` and drag `TermPulse.app` into `/Applications` (do **not** launch directly from inside the `.dmg`).
2. **Clear quarantine attribute**: Open **Terminal** and run:
   ```bash
   xattr -cr /Applications/TermPulse.app
   ```
3. **Open TermPulse**: Launch `TermPulse` from `/Applications` (or run `open /Applications/TermPulse.app`).

<details>
<summary>Still blocked on macOS? Troubleshooting steps</summary>

- **`Permission denied`**: Prefix with `sudo`:
  ```bash
  sudo xattr -cr /Applications/TermPulse.app
  ```
- **Still reports invalid signature**: Ad-hoc re-sign locally once:
  ```bash
  codesign --force --deep --sign - /Applications/TermPulse.app
  ```
- **"Cannot verify developer"**: Go to **System Settings → Privacy & Security** and click **Open Anyway**.
- **Architecture mismatch**: Use `aarch64.dmg` on Apple Silicon (M1–M4) and `x64.dmg` on Intel Macs.

</details>

### Auto-Update Mechanism
- **Desktop (`tauri-plugin-updater`)**: Silently checks for updates on startup (primary cloud mirror + GitHub Releases fallback), verifies the bundled Minisign public key signature, and installs & restarts with one click.
- **Android (`AndroidUpdater.kt`)**: Streams ARM64 APKs over allowlisted HTTPS endpoints, verifies **SHA-256** checksums, checks signing certificate compatibility before invoking Android's PackageInstaller, and guides backup/reinstall if a certificate mismatch occurs.
  > **Android upgrade note**: Persistent release signing started in `v1.2.2`. Users still on `v1.2.1` or earlier should export an encrypted backup bundle first, uninstall the old APK, install the new APK, and import the bundle (all upgrades from `v1.2.2+` install directly in place).

---

## Desktop Keyboard Shortcuts

| Action | Windows / Linux | macOS |
| --- | --- | --- |
| Open Command Palette (sessions / hosts / snippets / actions) | `Ctrl + K` | `Cmd + K` |
| Toggle / focus Smart Command Bar | `Ctrl + /` | `Cmd + /` |
| Zoom terminal font in / out / reset | `Ctrl + = / - / 0` | `Cmd + = / - / 0` |
| Search terminal scrollback | `Ctrl + F` | `Cmd + F` |
| Copy / Paste in terminal | `Ctrl + Shift + C` / `V` | `Cmd + C` / `V` |
| Split pane right / down | `Ctrl + Shift + D` / `E` | `Cmd + Shift + D` / `E` |
| Toggle Broadcast Input / Zoom active pane | `Ctrl + Shift + B` / `Z` | `Cmd + Shift + B` / `Z` |
| Navigate between split panes | `Alt + Arrow Keys` | `Option + Arrow Keys` |
| New Quick Connect tab | `Ctrl + Shift + T` | `Cmd + T` |
| Close active pane / tab (preserves shell `Ctrl+W`) | `Ctrl + Shift + W` | `Cmd + W` |
| Switch to workspace tab 1–9 | `Alt + 1..9` | `Cmd + 1..9` |
| Previous / Next workspace tab | `Ctrl + Shift + [` / `]` | `Cmd + Shift + [` / `]` |
| TUI completion select / accept / dismiss | `↑↓` / `Tab` / `Esc` | `↑↓` / `Tab` / `Esc` |
| Atomic save & upload in remote editor | `Ctrl + S` | `Cmd + S` |

---

## Architecture

```mermaid
flowchart LR
  subgraph Frontend["Vue 3 + TypeScript + Pinia"]
    UI["Multi-Tab / Split Workspace / Live Monitor / SFTP & Editor"]
    Xterm["@xterm/xterm 6 (WebGL / Search / CWD & OSC 133)"]
    Comp["Agent-TUI Completion (Rules + History + Snippets + Paths)"]
    I18n["i18n Engine (en / zh-CN + System Locale Detection)"]
    Upd["In-App Updater (tauri-plugin-updater)"]
  end

  subgraph Core["Tauri 2 + Rust (crates/ssh-core)"]
    SSH["russh Transport (TOFU / 2FA / Agent / ProxyJump / Backpressure)"]
    Meta["SFTP-Meta Channel (Browsing & Path Completion)"]
    Xfer["SFTP-Transfer Channel (6-way Concurrency / Atomic .part)"]
    Tel["Telemetry Isolated exec Channel (CPU / Mem / Services / Docker)"]
    Store["SQLite + OS Keyring / Argon2id-AES256-GCM Vault"]
  end

  UI & Xterm & Comp & I18n <-->|"Tauri IPC / Channel"| SSH & Meta & Xfer & Tel & Store
  Upd -.->|"HTTPS + Minisign"| Cloud["Cloud Mirror / GitHub Releases"]
  SSH & Meta & Xfer & Tel <-->|"Single Multiplexed SSH Connection"| Server["Remote Linux / OpenSSH Server"]
```

### Repository Layout
```text
TermPulse/
├── src/                        # Vue 3 + TypeScript frontend (desktop & mobile terminal, i18n, TUI completion, monitor, SFTP & editor)
├── src-tauri/                  # Tauri 2 host, IPC commands, SAF bridge, and updater config
├── mobile/android/             # Android native overlay (safe-area/IME insets, KeepAlive service, in-app APK updater)
├── crates/ssh-core/            # GUI-independent Rust library (SSH, ProxyJump, SFTP, Telemetry, AI, Vault, Locale)
├── site/                       # Official static download portal (auto-synced downloads.json & SHA-256 table)
├── tests/docker/               # Local OpenSSH 9.9 Docker test matrix (standard / no-SFTP / host-key rotation)
├── docs/                       # Architecture plans and UI design specifications
└── .github/workflows/          # Desktop + Android CI, signed releases, and cloud mirror sync workflows
```

---

## Local Development & Building

### 1. Prerequisites
- **Common**: Node.js 22+, `pnpm 10+`, Rust stable (with `clippy` and `rustfmt`).
- **Linux (Ubuntu / Debian)**:
  ```bash
  sudo apt-get update && sudo apt-get install -y \
    libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libdbus-1-dev pkg-config xdg-utils
  ```
- **macOS**: Xcode Command Line Tools (`xcode-select --install`).
- **Windows**: WebView2 Runtime + Rust (MSVC or MinGW-w64 GNU).

### 2. Run & Test Locally
```bash
git clone https://github.com/pppolf/TermPulse.git
cd TermPulse
pnpm install

# Frontend unit tests (Vitest), typecheck, and production build
pnpm typecheck
pnpm test
pnpm build

# Launch desktop hot-reload development mode
pnpm tauri dev
```

### 3. Local Docker SSH / ProxyJump / SFTP / Telemetry Integration Tests
```bash
# Windows PowerShell
.\tests\docker\init-test-keys.ps1
# macOS / Linux
bash tests/docker/init-test-keys.sh

docker compose -f tests/docker/docker-compose.yml up -d --build
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

### 4. Packaging & Automated Releases
- **Local builds**:
  - Windows: `pnpm tauri build --bundles nsis`
  - macOS: `pnpm tauri build`
  - Linux: `pnpm tauri build --bundles deb,appimage`
- **CI/CD release pipeline**:
  Pushing a tag such as `v1.3.0` triggers [.github/workflows/release-desktop.yml](.github/workflows/release-desktop.yml):
  1. Builds and signs Windows (NSIS/MSI), macOS (Apple Silicon & Intel), Linux (AppImage/deb), Android (ARM64 APK), and `latest.json`:
     - Desktop auto-updates require `TAURI_SIGNING_PRIVATE_KEY` (plus optional `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`);
     - Official Android releases require persistent keystore secrets (`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, optional `ANDROID_KEY_PASSWORD`) and optional `ANDROID_CERT_SHA256` fingerprint pinning;
  2. Publishes the GitHub Release once all targets succeed;
  3. Optionally syncs assets, `latest.json`, and `downloads.json` to the self-hosted HTTPS mirror when `DEPLOY_*` secrets are configured.

---

## Roadmap

- [x] **v1.0.0 — Cross-Platform Desktop Release** (Windows / macOS / Linux, Agent-TUI completion, live telemetry, dual-channel SFTP & inline editor, ProxyJump, signed auto-updater)
- [x] **v1.1.0 — Security & Productivity Upgrade** (interactive 2FA, master-passphrase fallback vault, `known_hosts` manager, in-app context menus, split panes & safe broadcast input, SSH `-L`/`-R`/`-D` port forwarding, SOCKS5/HTTP proxies, resumable SFTP, batch operations, `chmod`, CodeMirror 6 editor)
- [x] **v1.1.1–v1.1.2 — Android ARM64 Mobile & In-App APK Updater** (touch terminal & sticky aux keys, edge-to-edge safe-area & IME support, SAF transfers, weak-network probe & draft preservation, foreground KeepAlive service, SHA-256 verified APK updater)
- [x] **v1.2.0–v1.2.2 — Shell Integration, AI Drafts, `tmux` & Persistent Android Signing** (OSC 133/633, Ghost Text, optional `#` AI drafts, 44 CLI specs, `tmux` recovery, host environment tags & auto-reconnect, Command Palette, telemetry sparklines & Docker discovery, port-forward diagnostics, persistent Android signing)
- [x] **v1.3.0 — Full Internationalization (English & Simplified Chinese)** (POSIX `LC_ALL`/`LANGUAGE`/`LC_MESSAGES`/`LANG` + WebView locale detection with English fallback, instant non-disruptive language switching, English bundle metadata)
- [ ] **Next — iOS Support & End-to-End Encrypted Cross-Device Sync** (see [docs/DEVELOPMENT_PLAN.md](docs/DEVELOPMENT_PLAN.md))

---

## License

Released under the [MIT License](LICENSE). Issues and Pull Requests are welcome!
