# Changelog

All notable changes to **TermPulse** are documented in this file.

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
