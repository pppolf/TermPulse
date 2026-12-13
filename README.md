<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="TermPulse Logo" width="88" height="88" />

# TermPulse

**Open-source cross-platform SSH workbench · Split-pane terminal · Agent-TUI completion · Live server telemetry · Dual-channel SFTP**

*A fast, native SSH client and server operations workbench for Windows, macOS, Linux, and Android.*

**English** | [简体中文](README_zh.md) · [Official Website](https://termpulse.yanghyy.com)

[![Website](https://img.shields.io/badge/Website-termpulse.yanghyy.com-0067c0?style=flat-square)](https://termpulse.yanghyy.com)
[![Release](https://img.shields.io/github/v/release/pppolf/TermPulse?style=flat-square&color=2563eb)](https://github.com/pppolf/TermPulse/releases/latest)
[![Platforms](https://img.shields.io/badge/Platforms-Windows%20%7C%20macOS%20%7C%20Linux%20%7C%20Android-64748b?style=flat-square)](#download--installation)
[![License: MIT](https://img.shields.io/badge/License-MIT-22c55e.svg?style=flat-square)](LICENSE)

<br />

<a href="https://termpulse.yanghyy.com/#demo-stage-anchor">
  <img src="docs/media/en/hero-promo.webp" alt="TermPulse — Autoplaying 6-Module Product Film: Split-Pane SSH, Live RTX GPU & Docker Telemetry, Agent-TUI & AI Guard, Dual-Channel SFTP, Port Forwards & Android Mobile" width="100%" />
</a>

<sub>▶ Autoplaying highlight reel · <a href="https://termpulse.yanghyy.com/#demo-stage-anchor">Watch full 65s HD film with sound & interactive chapters</a> · <a href="https://termpulse.yanghyy.com/media/promo-en.mp4">Direct MP4 (1280×720)</a></sub>

</div>

---

## Why TermPulse?

Managing remote servers daily often means juggling heavy Electron terminals, paywalled sync accounts, separate SFTP apps, and ad-hoc monitoring commands. **TermPulse** unifies these everyday workflows into a single lightweight, native **Tauri 2 + Rust** workbench with zero plaintext credential storage:

| Dimension | TermPulse | Typical Electron / Commercial Clients |
| --- | --- | --- |
| **Runtime & Installer Size** | **Native Rust + Tauri 2** (~7 MB Windows / ~9.5 MB macOS) | Bundled Chromium/Electron (~150–300 MB+) |
| **License & Account Wall** | **100% MIT Open Source**, no login, no telemetry | Closed-source or freemium paywalls & mandatory accounts |
| **Live Server & GPU Monitor** | Built-in CPU, Memory, Network, **NVIDIA/AMD GPU**, Docker & systemd | Usually missing or requires separate remote agent install |
| **SFTP & Remote Editor** | **Dual-channel SFTP** (6-way parallel, resume, CWD sync) + **CodeMirror 6** | Single-channel blocking transfers or external editor round-trips |
| **Completion & AI Safety** | 4-source Agent-TUI + optional `#` AI drafts with **static risk guard (never auto-runs)** | Often absent or lacks static destructive-command guardrails |
| **Security & Updates** | OS Keyring + **Argon2id/AES-256-GCM v2 AAD vault**, TOFU, **Minisign** updates | Frequently plaintext configs or unsigned auto-updates |
| **Mobile Companion** | **Native Android ARM64 APK** included with encrypted backup migration | Desktop-only or paid mobile tier |

---

## Interactive Demos & Full Feature Walkthrough

> All previews below are captured directly from the real TermPulse desktop & mobile UI in 24-bit Animated WebP and **autoplay automatically** on GitHub. For the complete **65-second HD film with soundtrack & interactive chapters**, watch on **[termpulse.yanghyy.com/#video-tour](https://termpulse.yanghyy.com/#demo-stage-anchor)** ([Direct MP4](https://termpulse.yanghyy.com/media/promo-en.mp4)).

### 1. Split-Pane Terminal, `tmux` Recovery, `Ctrl+K` Palette & Live GPU / Docker Telemetry
Up to 8 panes multiplexed over a single SSH connection with automatic remote `tmux` detection, vim-safe Broadcast Input, global `Ctrl+K` fuzzy jump, and agentless live CPU / NVIDIA RTX GPU / Memory / Network sparklines plus 1-click Docker container & `systemd` service log inspection:

![TermPulse split-pane SSH, tmux recovery, Ctrl+K palette, and live NVIDIA GPU & Docker telemetry](docs/media/en/demo-terminal-telemetry.webp)

### 2. Four-Source Agent-TUI Completion & Optional `#` AI Static Guardrail
Unified completion across **44+ CLI specs**, live SFTP paths, smart history, and `{{var}}` snippets (silenced on `password:` / OTP prompts), paired with optional `#` natural-language drafts featuring deterministic `Safe` vs `High-Risk` red guardrails — strictly draft-only and never auto-executing:

![TermPulse Agent-TUI completion and optional AI command drafts with static risk guard](docs/media/en/demo-completion-ai.webp)

### 3. Dual-Channel SFTP, CodeMirror 6, `-L/-R/-D` Port Forwards, Zero-Plaintext Vault & Android ARM64
CWD-synced SFTP browsing isolated from **6-way concurrent transfers** (pause/resume), inline **CodeMirror 6** editing (`Ctrl+S` atomic `.part` save preserving POSIX permissions), visual `-L / -R / -D` port forwarding metrics, OS Keyring / Argon2id zero-plaintext credentials, instant Dark/Light switching, and the native **Android ARM64** mobile workbench:

![TermPulse dual-channel SFTP, CodeMirror 6 editor, SSH port forwards, zero-plaintext keyring, theme switch, and native Android ARM64 app](docs/media/en/demo-sftp-forwards-mobile.webp)

---

## Overview

- **One multiplexed SSH connection**: Interactive terminal, live server telemetry, SFTP browsing, and concurrent file transfers share a single encrypted connection without interfering with one another.
- **Completion strictly decoupled from execution**: Smart TUI suggestions and optional AI command drafts always populate the draft buffer for review—never auto-pressing Enter.
- **Native feel across desktop & mobile**: Smooth Dark / Light / System themes, 5 terminal color palettes, instant English & Simplified Chinese switching without dropping sessions, and cryptographically verified in-app updates.

---

## Key Features

### 1. Multi-Tab, Split-Pane & Broadcast SSH Terminal
- **Flexible split workspaces**: Horizontal and vertical recursive splits up to 8 panes per workspace with draggable dividers, single-pane zoom, geometric `Alt+Arrow` focus navigation, and zero scrollback loss.
- **Safe Broadcast Input**: Type simultaneously across multiple servers while automatically skipping non-focused panes running full-screen apps (`vim`, `top`, `htop`).
- **Smooth rendering & fast navigation**: On-demand GPU-accelerated terminal rendering, in-terminal scrollback search (`Ctrl/Cmd+F`), clickable URLs (`Ctrl/Cmd+Click`), live font zoom (`Ctrl/Cmd+=/−/0`), global **Command Palette (`Ctrl/Cmd+K`)**, in-app context menu, and `.log` session export. Responsive `Ctrl+C` even under heavy log output.
- **Remote `tmux` detection & recovery**: Automatically discovers existing detached or active `tmux` sessions on connect and offers one-click safe `attach`.
- **Production guardrails**: Per-host environment badges (`PROD` / `STAGING` / `DEV` / `TEST`) across sidebar, tabs, and pane headers; optional startup command; automatic reconnect with exponential backoff while preserving drafts; multiline paste confirmation; and active-session window close protection.

### 2. Agent-TUI Smart Completion, Shell Integration & Optional AI Drafts
- **Dual-entry unified completion & Ghost Text**:
  - **Cursor-anchored terminal popup**: Appears near your cursor while typing directly in the terminal and automatically stays silent on `password:`, `passphrase`, or `OTP` prompts.
  - **Keyboard-first Command Bar**: Navigate with `↑↓`, accept with `Tab` or `→` (inline Ghost Text), and insert into the terminal without auto-executing.
- **Four-source merged suggestions**:
  - **44+ built-in CLI specs** (Docker, Kubernetes, Helm, systemd, pm2, databases, firewalls, networking tools, and more) plus custom JSON rules in Settings;
  - **Live remote paths** resolved over SFTP for both absolute and relative paths;
  - **Smart command history** ranked by frequency and recency while filtering sensitive entries;
  - **Reusable snippets** with `{{var}}` Tab placeholder jumps.
- **Remote Shell Integration (OSC 133 / OSC 633)**: Displays a clickable exit-code pill for the previous command so failed commands can be refilled and inspected immediately, with ready-to-copy Bash and Zsh setup snippets.
- **Optional `#` AI natural-language drafts**: Off by default. Connects to OpenAI, DeepSeek, local Ollama, or any OpenAI-compatible endpoint. Every generated command includes a concise explanation and static risk level (`Low` / `Medium` / `High`) and **only populates the draft for manual review**.

### 3. Live Server Telemetry Sidebar
- Monitors server health over an isolated SSH `exec` channel with zero interference to your interactive terminal (automatically pausing whenever the sidebar is hidden or the app is backgrounded):
  - **Cross-OS support**: Native metrics for Linux, macOS, and FreeBSD;
  - **Real-time sparklines & host overview**: Hostname, one-click copyable IP, OS distribution, CPU core count, uptime, and live CPU, memory, and network throughput trend charts;
  - **Docker containers & system services**: Lists running containers alongside `systemd` / OpenRC services, with one-click safe insertion of `docker logs -f`, `systemctl status`, or `journalctl` commands into the Command Bar.

### 4. Dual-Channel SFTP & Built-In Remote Code Editor
- **Dual-channel isolation & high-speed concurrency**: Separates SFTP browsing/path completion from high-throughput file transfers inside the same SSH connection, supporting drag-and-drop and 6-way concurrent recursive folder uploads and downloads.
- **Pause, resume & atomic overwrite**: Pause and resume large single-file transfers safely with partial-file protection, and overwrite existing remote files atomically while preserving POSIX permissions.
- **Automatic terminal CWD sync**: Running `cd` in the terminal automatically keeps the SFTP file browser synchronized. Includes symlink target display, multi-column sorting, per-host directory bookmarks, multi-select batch download/chmod/delete, and a visual `rwx` + octal permission editor.
- **Built-in remote code editor**: Syntax highlighting for 19 languages and config formats (Shell, Nginx, Dockerfile, YAML, JSON, TOML, INI/`.env`/systemd, JS/TS, Python, Rust, Go, SQL, HTML, CSS, XML, Markdown, Diff, and more), with find & replace, code folding, synced Dark/Light themes, and `Ctrl/Cmd+S` atomic save.

### 5. Zero-Plaintext Security, Port Forwarding & Proxy Tunneling
- **Zero-plaintext credential storage**: Passwords, private keys, passphrases, proxy credentials, and AI API keys live exclusively in your OS native secure storage (Windows Credential Manager, macOS Keychain, or Linux Secret Service). On systems without a keyring, TermPulse automatically switches to a master-passphrase-protected **Argon2id + AES-256-GCM** encrypted vault with configurable idle auto-lock.
- **TOFU & host-key protection**: Displays server SHA-256 fingerprints before sending credentials on first connect, hard-blocks authentication if a host key unexpectedly changes, and includes a built-in `known_hosts` manager.
- **Full authentication & migration**: Supports passwords, multi-round interactive 2FA (`keyboard-interactive` / OTP / PAM), Ed25519 / ECDSA / RSA private keys, local SSH Agent, `~/.ssh/config` import (with recursive `Include` and `ProxyJump` linking), and encrypted backup bundles.
- **SSH Port Forwarding (`-L` / `-R` / `-D`)**: Visual workspace for Local, Remote, and Dynamic SOCKS5 tunnels with live connection counts, traffic metrics, actionable error diagnostics, saved per-host rules, and automatic cleanup on disconnect.
- **Multi-hop `ProxyJump` & proxy tunneling**: Chain up to 5 bastion hops with hop-by-hop host-key verification, or connect through SOCKS5 and HTTP `CONNECT` proxies.

### 6. Native Android Mobile Companion
- Full SSH terminal and SFTP access built for **Android 10+ (ARM64)** phones and tablets.
- Touch-friendly terminal with sticky `Ctrl` / `Esc` / `Tab` / arrow auxiliary key bar, edge-to-edge safe-area and soft-keyboard adaptation, system file transfers, weak-network draft preservation, foreground keep-alive, and verified in-app APK upgrades.

---

## Download & Installation

- **Official Website (Direct Mirror)**: [https://termpulse.yanghyy.com](https://termpulse.yanghyy.com)
- **GitHub Releases**: [https://github.com/pppolf/TermPulse/releases/latest](https://github.com/pppolf/TermPulse/releases/latest)

| Platform | Recommended Package | Verified In-App Updates |
| --- | --- | --- |
| **Windows (x64)** | `TermPulse_*_x64-setup.exe` / `.msi` | ✅ |
| **macOS (Apple Silicon)** | `TermPulse_*_aarch64.dmg` | ✅ |
| **macOS (Intel)** | `TermPulse_*_x64.dmg` | ✅ |
| **Linux (x64)** | `TermPulse_*_amd64.AppImage` / `.deb` | ✅ (AppImage) |
| **Android (ARM64)** | `TermPulse_*_android_arm64.apk` (Android 10+) | ✅ (SHA-256 verified) |

### macOS First-Launch Guide

Because open-source community builds are not notarized with a paid Apple Developer certificate yet, macOS Gatekeeper may display **"TermPulse is damaged and can't be opened"** or **"cannot be verified"** on first launch. Complete these 3 steps once:

1. Open the `.dmg` and drag `TermPulse.app` into `/Applications` (do not launch directly inside the `.dmg`).
2. Open **Terminal** and clear the quarantine attribute:
   ```bash
   xattr -cr /Applications/TermPulse.app
   ```
3. Launch `TermPulse` from `/Applications`.

<details>
<summary>Still blocked on macOS? Troubleshooting</summary>

- **`Permission denied`**: Run with `sudo`:
  ```bash
  sudo xattr -cr /Applications/TermPulse.app
  ```
- **Invalid signature message**: Ad-hoc re-sign locally once:
  ```bash
  codesign --force --deep --sign - /Applications/TermPulse.app
  ```
- **"Cannot verify developer"**: Open **System Settings → Privacy & Security** and click **Open Anyway**.
- **Architecture check**: Choose `aarch64.dmg` for Apple Silicon (M1–M4) and `x64.dmg` for Intel Macs.

</details>

### Linux AppImage Quick Start

```bash
chmod +x TermPulse_*_amd64.AppImage
./TermPulse_*_amd64.AppImage
```

Debian and Ubuntu users can also install the `.deb` package with `sudo dpkg -i TermPulse_*_amd64.deb`.

### Automatic Updates

TermPulse checks for new releases automatically and verifies every update before installation—using Minisign signatures on desktop and SHA-256 plus certificate verification on Android—with automatic fallback between the official cloud mirror and GitHub Releases.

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

## Security, Privacy & Code Signing

- **Security Policy**: See [SECURITY.md](SECURITY.md) for vulnerability reporting and security architecture details.
- **Code Signing & Privacy Policy**: See [CODE_SIGNING_POLICY.md](CODE_SIGNING_POLICY.md). TermPulse collects zero telemetry and will not transfer any information to other networked systems unless specifically requested by the user.

---

## License

TermPulse is open-source software released under the [MIT License](LICENSE). Issues and Pull Requests are welcome!
