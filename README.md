<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="TermPulse Logo" width="88" height="88" />

# TermPulse

**开源跨平台 SSH 终端 · 实时服务器监控 · Agent-TUI 智能补全 · 高速 SFTP 工作台**

*基于 Tauri 2 + Vue 3 + Rust（`russh` / `russh-sftp` / `rusqlite`）构建，面向开发者与运维人员的原生桌面终端工作台。*

[![Release](https://img.shields.io/github/v/release/pppolf/TermPulse?style=flat-square&color=2563eb)](https://github.com/pppolf/TermPulse/releases/latest)
[![Desktop CI](https://img.shields.io/github/actions/workflow/status/pppolf/TermPulse/ci-desktop.yml?branch=main&style=flat-square&label=Desktop%20CI)](https://github.com/pppolf/TermPulse/actions/workflows/ci-desktop.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-22c55e.svg?style=flat-square)](LICENSE)
[![Platforms](https://img.shields.io/badge/Platforms-Windows%20%7C%20macOS%20%7C%20Linux-64748b?style=flat-square)](#安装与下载)
[![Tauri 2](https://img.shields.io/badge/Tauri-2.x-24c8db?style=flat-square&logo=tauri&logoColor=white)](https://v2.tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-russh%20%2B%20tokio-dea584?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)

</div>

---

## 为什么做 TermPulse？

日常管理 Linux 服务器时，我们常常需要在 SSH 终端、SFTP 工具、服务器监控面板和本地编辑器之间反复切换。**TermPulse** 将这些高频工作流整合进一个轻量、克制、零明文凭据落盘的原生桌面应用中：

- **输入命令即享 Agent-TUI 风格智能补全**：无论直接在终端输入还是使用底部命令栏，都会弹出等宽 TUI 下拉候选框，**补全与执行严格解耦**（绝不误发回车）。
- **连接即见服务器实时脉搏（Pulse）**：侧边栏通过独立 SSH `exec` 通道实时采集 CPU、内存、磁盘、网络吞吐与后台运行服务，完全不干扰你的交互终端。
- **高效 SFTP + 终端目录自动跟随 + 在线编辑**：在终端里 `cd`，下方文件树自动同步；大目录 6 路并发上传；双击远程配置文件即可在线编辑并原子覆盖保存。
- **内置云端自动更新**：签名校验（Minisign）+ 主备双更新源，新版本发布后客户端自动提示并一键安装重启。

---

## 核心特性

### 1. 高性能多标签、分屏与广播终端
- **原生级视觉体验**：支持 **深色 / 浅色 / 跟随系统** 外观一键切换，内置 `Inter Variable` 与 `JetBrains Mono Variable` 字体、`@lucide/vue` 线性图标与 5 套终端配色主题（Slate / Dracula / Nord / One Dark / Solarized Light）。
- **终端分屏（Split Panes）与安全广播输入**：支持递归二叉树左右/上下自由分屏（每工作区最多 8 窗格、可拖拽/键盘调节分隔条、单窗格缩放、几何方向焦点切换，分合屏全程零缓冲丢失）与 **多窗格广播输入**（自动保护跳过处于 `vim`/`top` 等全屏程序的非焦点窗格）；支持应用内终端右键快捷菜单、选中复制/右键粘贴偏好与 `.log` 会话日志导出。
- **流畅渲染与协议级背压**：基于 `@xterm/xterm 6` + `Fit` + `Unicode11` + 终端内搜索（`Ctrl/Cmd + F`）+ **按需 WebGL GPU 加速**（仅焦点窗格启用，隐藏或 GPU 丢失自动回退 DOM）；Rust 侧 16ms/32KB 输出合并 + 256KB/64KB 高低水位背压与独立写队列，海量刷屏下 `Ctrl+C` 响应 `< 1s`。
- **防误操作护栏**：多行粘贴安全确认弹窗、Alternate Screen（`vim` / `top` / `htop`）防误填锁定、屏蔽桌面 WebView 误触刷新与右键浏览器菜单。

### 2. Agent-TUI 风格智能补全（补全与执行严格解耦）
- **双入口统一菜单**：
  - **终端光标跟随**：在终端直接敲命令时自动在光标处弹出 TUI 选项框（贴近底边自动向上翻转，遇到 `password:` / `passphrase` / `OTP` 等敏感提示行自动静默）。
  - **底部命令栏**：支持 `↑↓` 选择、`Tab` 补全、`Enter` 仅填入终端（不自动回车）、`Esc` 收起，支持跨浏览器 IME 选字保护与多行一键转单行。
- **四源融合候选**：
  - `[规则]` 内置 22 个高频开发/运维命令声明式规则（含子命令与选项枚举）+ 支持设置页自定义 JSON 规则；
  - `[路径]` 复用实时 SFTP 元数据通道补全绝对路径与相对路径；
  - `[历史]` Rust 内存高频/时间衰减模糊索引（1 万条历史 P95 `< 100ms`，自动脱敏过滤密码与空格开头命令）；
  - `[收藏]` 可复用命令片段（支持 `{{var}}` Tab 占位符跳转）。

### 3. 侧边栏实时服务器监控（Live Telemetry）
- 复用当前 SSH 连接经独立 `exec` 通道轻量采集（4s 超时，零干扰 PTY），连接成功自动展示：
  - **主机信息**：主机名、一键复制 IP、完整系统发行版、CPU 核数与运行时长；
  - **核心指标**：CPU 使用率（`/proc/stat` 双采样差值精确计算）、Load Average、内存 / Swap、各挂载点磁盘占用、网卡实时 Rx/Tx 吞吐速率；
  - **后台运行服务**：自动识别 `systemd`（`systemctl`）→ Alpine OpenRC → 容器 `ps` 进程回退，支持关键字过滤并一键将 `systemctl status` / `journalctl` / `ps` 安全填入命令栏。

### 4. 高速双通道 SFTP、断点续传与 CodeMirror 6 在线编辑器
- **双通道隔离与并发目录传输**：单条 SSH 连接内分离 `SFTP-Meta`（目录浏览与补全）与 `SFTP-Transfer`（256 KiB 分片、16 并发读写包），支持原生拖放与 **6 路并发递归上传/下载**，大文件传输不阻塞命令补全。
- **大文件暂停/断点续传与原子覆盖保护**：单文件上传/下载支持暂停与断线续传（基于源文件大小+修改时间指纹生成确定性 `.part` 防错位续传），显式取消立即清理 `.part` 不破坏原文件；覆盖已有文件通过 `posix-rename@openssh.com` 原子替换并保留 POSIX 权限。
- **多选批量操作与权限管理**：支持复选框多选（`Shift+点击` 区间选择、`Ctrl+A` 全选）、右键快捷菜单、**批量下载 / 批量 `chmod` / 批量删除**，以及可视化 `rwx` + 八进制双向权限编辑器。
- **终端目录自动跟随**：被动 3 级路径感知（OSC 7 → OSC 0/2 标题 → Bash/Zsh/CentOS 提示符行），在终端执行 `cd` 后文件面板自动切换至对应目录。
- **CodeMirror 6 语法高亮远程编辑器**：按需动态分包加载，自动识别 Shell / Nginx / Dockerfile / YAML / JSON / TOML / INI(`.env`/systemd) / TS / Python / Rust / Go / SQL / HTML / CSS / Markdown / Diff 等 19 种模式，支持 `Ctrl/Cmd + F` 查找替换、代码折叠、括号匹配、明暗主题同步与 `Ctrl/Cmd + S` 原子保存上传。
- **可调布局**：上下拖拽分隔条自由调整文件面板高度（`180px` – `78%`），双击或点击按钮一键最大化工作区。

### 5. 零明文安全模型、端口转发与多级代理
- **TOFU + 指纹变更硬阻断 + `known_hosts` 管理**：首次连接在发送任何凭据前展示服务端 SHA256 主机密钥指纹；密钥变更立即硬阻断认证并对比新旧指纹；设置内提供 `known_hosts` 检索、复制与删除管理。
- **零明文落盘与主密码保险库**：密码、私钥 PEM、口令与代理密码仅存于系统安全存储（Windows Credential Manager / macOS Keychain / Linux Secret Service）；无桌面 Keyring 时自动启用用户主密码保护的 Argon2id + AES-256-GCM 加密保险库（`vault.enc`），内存敏感数据经 `Zeroizing` 擦除。
- **全形态认证（含交互式 2FA）**：支持密码、RFC 4256 多轮 `keyboard-interactive` / 2FA（OTP / PAM / partial-success）、私钥（Ed25519 / ECDSA / RSA）、本机 SSH Agent、主机内联配置与连接时交互认证框；支持 `~/.ssh/config`（含 `ProxyJump` 自动关联与递归 `Include` 展开）与加密配置包导入导出。
- **SSH 端口转发工作台（`-L` / `-R` / `-D`）**：可视化管理本地转发、远程转发与动态 SOCKS5 代理隧道，实时展示连接数与收发字节、一键复制监听地址、支持主机规则持久化与连接自动启动，断线自动释放端口。
- **多级 ProxyJump 与 SOCKS5 / HTTP 代理直连**：支持最多 5 跳链式跳板机（防环路、逐跳验指纹）与经 SOCKS5 / HTTP `CONNECT` 代理直连 SSH 或跳板机首跳。

---

## 安装与下载

推荐直接访问 **TermPulse 官方云端下载站**（免去 GitHub 限速）：
- **专属下载页**：[https://termpulse.yanghyy.com](https://termpulse.yanghyy.com)（备用入口：[https://yanghyy.com/termpulse/](https://yanghyy.com/termpulse/)）
- **GitHub Releases**：[https://github.com/pppolf/TermPulse/releases/latest](https://github.com/pppolf/TermPulse/releases/latest)

| 平台 | 推荐安装包 | 支持应用内自动更新 |
| --- | --- | --- |
| **Windows (x64)** | `TermPulse_*_x64-setup.exe`（NSIS）/ `.msi` | ✅ |
| **macOS (Apple Silicon)** | `TermPulse_*_aarch64.dmg` | ✅ |
| **macOS (Intel)** | `TermPulse_*_x64.dmg` | ✅ |
| **Linux (x64)** | `TermPulse_*_amd64.AppImage` / `.deb` | ✅（AppImage） |

> **macOS 提示**：首次打开未公证的开源构建版本时，若系统提示“无法验证开发者”，可执行 `xattr -cr /Applications/TermPulse.app` 或在「系统设置 → 隐私与安全性」中允许打开。

### 自动更新机制
TermPulse 内置基于 `tauri-plugin-updater` 的签名自动更新：
- 启动后静默检测云端更新清单（**云端镜像主源 + GitHub Releases 自动兜底**），亦可在「设置 → 应用更新」手动检查；
- 下载安装包后严格校验内置 Minisign 公钥签名，校验通过方可自动安装并重启，杜绝中间人篡改。

---

## 桌面端快捷键

| 操作 | Windows / Linux | macOS |
| --- | --- | --- |
| 打开 / 聚焦底部命令栏 | `Ctrl + /` | `Cmd + /` |
| 终端内搜索 | `Ctrl + F` | `Cmd + F` |
| 终端复制 / 粘贴 | `Ctrl + Shift + C` / `V` | `Cmd + C` / `V` |
| 向右分屏 / 向下分屏 | `Ctrl + Shift + D` / `E` | `Cmd + Shift + D` / `E` |
| 切换多窗格广播输入 / 缩放当前窗格 | `Ctrl + Shift + B` / `Z` | `Cmd + Shift + B` / `Z` |
| 分屏窗格方向焦点切换 | `Alt + 方向键` | `Option + 方向键` |
| 快速新建连接标签 | `Ctrl + Shift + T` | `Cmd + T` |
| 关闭当前标签（不抢占 Shell `Ctrl+W`） | `Ctrl + Shift + W` | `Cmd + W` |
| 切换第 1–9 个标签 | `Alt + 1..9` | `Cmd + 1..9` |
| 上一个 / 下一个标签 | `Ctrl + Shift + [` / `]` | `Cmd + Shift + [` / `]` |
| TUI 补全菜单选择 / 补全 / 关闭 | `↑↓` / `Tab` / `Esc` | `↑↓` / `Tab` / `Esc` |
| 在线编辑器原子保存并上传 | `Ctrl + S` | `Cmd + S` |

---

## 系统架构

```mermaid
flowchart LR
  subgraph Frontend["Vue 3 + TypeScript + Pinia"]
    UI["多标签工作台 / 实时监控侧栏 / SFTP & 在线编辑器"]
    Xterm["@xterm/xterm 6 (WebGL / Search / CWD 感知)"]
    Comp["Agent-TUI 补全引擎 (规则 + 历史 + 收藏 + 路径)"]
    Upd["应用内自动更新 (tauri-plugin-updater)"]
  end

  subgraph Core["Tauri 2 + Rust (crates/ssh-core)"]
    SSH["russh 传输层 (TOFU / Agent / ProxyJump / 背压)"]
    Meta["SFTP-Meta 通道 (目录浏览与路径补全)"]
    Xfer["SFTP-Transfer 通道 (6路并发 / .part 原子写)"]
    Tel["Telemetry 独立 exec 通道 (CPU / 内存 / 服务)"]
    Store["SQLite + OS Keyring / Argon2id-AES256-GCM Vault"]
  end

  UI & Xterm & Comp <-->|"Tauri IPC / Channel"| SSH & Meta & Xfer & Tel & Store
  Upd -.->|"HTTPS + Minisign 验签"| Cloud["云端更新源 / GitHub Releases"]
  SSH & Meta & Xfer & Tel <-->|"单条 SSH TCP 连接复用"| Server["远程 Linux / OpenSSH 服务器"]
```

### 仓库目录
```text
TermPulse/
├── src/                        # Vue 3 + TypeScript 前端（终端、TUI 补全、监控面板、SFTP 与编辑器）
├── src-tauri/                  # Tauri 2 桌面宿主、IPC 命令注册与自动更新配置
├── crates/ssh-core/            # 脱离 GUI 可独立测试的 Rust SSH / ProxyJump / SFTP / Telemetry / Vault 核心库
├── tests/docker/               # 本地 OpenSSH 9.9 Docker 靶机矩阵（常规 / 禁 SFTP / 指纹轮换）
├── docs/                       # 架构开发规划与 UI 设计规范
└── .github/workflows/          # 三端 CI 与自动签名发布 + 云端镜像同步工作流
```

---

## 本地开发与构建

### 1. 前置依赖
- **公共**：Node.js 22+、`pnpm 10+`、Rust stable（含 `clippy`、`rustfmt`）。
- **Linux（Ubuntu / Debian）**：
  ```bash
  sudo apt-get update && sudo apt-get install -y \
    libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libdbus-1-dev pkg-config xdg-utils
  ```
- **macOS**：Xcode Command Line Tools（`xcode-select --install`）。
- **Windows**：WebView2 Runtime + Rust（MSVC 或 MinGW-w64 GNU）。

### 2. 开发运行与测试
```bash
git clone https://github.com/pppolf/TermPulse.git
cd TermPulse
pnpm install

# 前端单元测试（Vitest）与类型检查构建
pnpm test
pnpm build

# 启动桌面端热重载开发模式
pnpm tauri dev
```

### 3. 本地 Docker SSH / ProxyJump / SFTP / Telemetry 集成测试
```bash
# Windows PowerShell
.\tests\docker\init-test-keys.ps1
# macOS / Linux
bash tests/docker/init-test-keys.sh

docker compose -f tests/docker/docker-compose.yml up -d --build
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

### 4. 三端打包与自动发布
- **本地构建**：
  - Windows：`pnpm tauri build --bundles nsis`
  - macOS：`pnpm tauri build`
  - Linux：`pnpm tauri build --bundles deb,appimage`
- **自动化发布（CI/CD）**：
  推送形如 `v1.0.1` 的 Tag 即可触发 [.github/workflows/release-desktop.yml](.github/workflows/release-desktop.yml)：
  1. 并行编译并签名 Windows (NSIS/MSI)、macOS (Apple Silicon & Intel)、Linux (AppImage/deb) 与 `latest.json`；
  2. 所有平台构建完成后自动公开 GitHub Release；
  3. 若配置了云端同步 Secrets（`DEPLOY_HOST` / `DEPLOY_USER` / `DEPLOY_SSH_KEY` / `DEPLOY_DIR` / `DEPLOY_BASE_URL`），自动将安装包与重写直链后的 `latest.json` 同步至自建 HTTPS 静态更新服务器。

---

## 路线图

- [x] **v1.0.0 — 桌面三端正式版**（Windows / macOS / Linux、Agent-TUI 补全、实时监控、高速 SFTP & 在线编辑、ProxyJump、签名自动更新）
- [x] **v1.1.0 — 桌面端安全加固与生产力进阶**（交互式 2FA、主密码保险库、`known_hosts` 管理、应用内右键菜单、终端分屏与安全广播输入、SSH `-L`/`-R`/`-D` 端口转发与 SOCKS5/HTTP 代理直连、SFTP 断点续传/批量操作/`chmod` 与 CodeMirror 6 语法高亮编辑器）
- [ ] **v2.0 — 移动端支持**（Android / iOS 触屏终端与快捷辅助键，规划见 [docs/DEVELOPMENT_PLAN.md](docs/DEVELOPMENT_PLAN.md)）

---

## 开源协议

本项目基于 [MIT License](LICENSE) 开源。欢迎提交 Issue 与 Pull Request！
