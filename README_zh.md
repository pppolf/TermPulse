<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="TermPulse Logo" width="88" height="88" />

# TermPulse

**开源跨平台 SSH 工作台 · 多窗格分屏终端 · Agent-TUI 智能补全 · 实时服务器监控 · 双通道 SFTP**

*面向开发者与运维人员的原生桌面与移动端 SSH 工作台，支持 Windows、macOS、Linux 与 Android。*

[English](README.md) | **简体中文** · [官方网站与高速下载](https://termpulse.yanghyy.com)

[![Website](https://img.shields.io/badge/Website-termpulse.yanghyy.com-0067c0?style=flat-square)](https://termpulse.yanghyy.com)
[![Release](https://img.shields.io/github/v/release/pppolf/TermPulse?style=flat-square&color=2563eb)](https://github.com/pppolf/TermPulse/releases/latest)
[![Platforms](https://img.shields.io/badge/Platforms-Windows%20%7C%20macOS%20%7C%20Linux%20%7C%20Android-64748b?style=flat-square)](#下载与安装)
[![License: MIT](https://img.shields.io/badge/License-MIT-22c55e.svg?style=flat-square)](LICENSE)

<br />

<a href="https://termpulse.yanghyy.com/#demo-stage-anchor">
  <img src="docs/media/zh/hero-promo.webp" alt="TermPulse — 自动播放六大核心模块实机宣传片：分屏终端、RTX GPU 与 Docker 监控、Agent-TUI 与 AI 护栏、双通道 SFTP、端口转发与 Android 移动端" width="100%" />
</a>

<sub>▶ 首页自动循环播放 · <a href="https://termpulse.yanghyy.com/#demo-stage-anchor">前往官网观看 65 秒完整配乐高清版（支持 6 章节跳转）</a> · <a href="https://termpulse.yanghyy.com/media/promo-zh.mp4">直接打开 MP4（1280×720）</a></sub>

</div>

---

## 为什么选择 TermPulse？

日常管理远程服务器时，往往需要在笨重的 Electron 终端、带账号墙的商业客户端、独立 SFTP 工具与监控命令之间频繁切换。**TermPulse** 基于 **Tauri 2 + Rust** 打造，将全部高频运维场景整合进一个原生轻量、零明文凭据落盘的工作台：

| 对比维度 | TermPulse | 常见 Electron / 商业闭源客户端 |
| --- | --- | --- |
| **底层架构与体积** | **原生 Rust + Tauri 2**（Windows 安装包仅 ~7 MB / macOS ~9.5 MB） | 内嵌 Chromium/Electron（动辄 150~300 MB+） |
| **开源与账号限制** | **100% MIT 完全开源**，免登录、无广告、零遥测 | 闭源收费墙、功能阉割或强制云账号登录 |
| **实时服务器与 GPU 监控** | 内置 CPU、内存、网络、**NVIDIA/AMD 显卡**、Docker 与 systemd（免装 Agent） | 多数缺失或需要远端额外安装监控服务端 |
| **SFTP 与远程编辑** | **双通道隔离 SFTP**（6 并发、断点续传、跟随 `cd`）+ **CodeMirror 6 编辑器** | 单通道传输阻塞浏览，或需下载回本地改完再传 |
| **补全与 AI 安全边界** | 四源 Agent-TUI 补全 + 可选 `#` AI 草稿，**静态高危拦截、绝不自动执行** | 缺少运维语境补全或缺乏静态高危命令兜底 |
| **安全与自动更新** | 系统 Keyring + **Argon2id/AES-256-GCM v2 AAD 保险库**、TOFU、**Minisign 验签** | 部分明文落盘配置或无密码学验签更新 |
| **移动端配套** | **原生 Android ARM64 APK**，支持加密备份包一键跨端迁移 | 仅桌面端或移动端单独付费 |

---

## 实机演示与全功能巡礼

> 以下演示均直接由 TermPulse 真实桌面端与移动端 UI 录制，采用 24-bit 真彩动态 WebP 在 GitHub 页内**自动循环播放**。完整 **65 秒配乐高清版与 6 章节交互跳转**请前往 **[termpulse.yanghyy.com/#video-tour](https://termpulse.yanghyy.com/#demo-stage-anchor)**（[直链 MP4](https://termpulse.yanghyy.com/media/promo-zh.mp4)）。

### 1. 多窗格分屏、`tmux` 恢复、`Ctrl+K` 全局跳转与 GPU / Docker 实时监控
单条 SSH 连接最高 8 窗格复用，连接自动检测远端 `tmux` 会话、支持安全广播输入与 `Ctrl+K` 模糊直达；免装远端 Agent 实时流动展示 CPU / NVIDIA RTX 4090 GPU / 内存 / 网络趋势图，并支持一键将 Docker 容器与 `systemd` 服务日志安全填入命令栏：

![TermPulse 多窗格分屏、tmux 恢复、Ctrl+K 全局面板与 NVIDIA GPU / Docker 实时监控演示](docs/media/zh/demo-terminal-telemetry.webp)

### 2. Agent-TUI 四源智能补全 & 可选 `#` AI 静态高危护栏
融合 **44+ 套内置 CLI 规则**、远端 SFTP 实时路径、智能历史与 `{{var}}` 收藏片段（密码/OTP 提示自动静默），搭配可选 `#` 自然语言 AI 命令草稿与确定性静态风险分级（高危 `rm -rf` 红色警示）——结果永远停留在草稿待人工确认，绝不自动按回车：

![TermPulse Agent-TUI 四源智能补全与 AI 自然语言命令草稿静态高危拦截演示](docs/media/zh/demo-completion-ai.webp)

### 3. 双通道 SFTP 与 CodeMirror 6、`-L/-R/-D` 端口转发、零明文安全与 Android ARM64 客户端
终端 `cd` 自动跟随目录 + **6 路并发传输队列**（支持暂停续传）+ 内置 **CodeMirror 6**（19 种语法高亮、`Ctrl+S` `.part` 原子保存保留 `0644` 权限）；可视化 `-L / -R / -D` 端口转发实时流量统计、系统原生密钥链 / Argon2id 零明文凭据库、深浅主题无感瞬切，以及真机响应式 **Android ARM64** 移动工作台：

![TermPulse 双通道 SFTP 传输队列、CodeMirror 6 在线编辑、SSH 端口转发、零明文密钥库、明暗主题瞬切与 Android ARM64 移动客户端演示](docs/media/zh/demo-sftp-forwards-mobile.webp)

---

## 项目简介

- **单条 SSH 连接四通道复用**：交互终端、实时服务器监控、SFTP 目录浏览与并发文件传输共享同一条加密连接，互不干扰。
- **补全与执行严格解耦**：无论 Agent-TUI 智能补全还是可选的 AI 自然语言命令草稿，都仅填入草稿供人工确认，绝不误发回车。
- **跨平台原生体验**：支持深色 / 浅色 / 跟随系统外观、5 套终端配色、中英文即时无损切换，以及签名校验的应用内自动更新。

---

## 核心特性

### 1. 多标签、分屏与广播 SSH 终端
- **灵活的分屏工作区**：支持水平 / 垂直递归分屏（每工作区最多 8 窗格）、可拖拽分隔条、单窗格缩放、`Alt + 方向键` 几何焦点切换，分合屏全程零缓冲丢失。
- **安全广播输入**：同时向多个服务器输入指令，并自动跳过处于 `vim`、`top`、`htop` 等全屏程序的非焦点窗格，防止误操作。
- **流畅渲染与效率工具**：按需 GPU 加速渲染、终端回滚搜索（`Ctrl/Cmd + F`）、可点击 URL（`Ctrl/Cmd + 点击`）、字号实时缩放（`Ctrl/Cmd + =/−/0`）、全局**命令面板（`Ctrl/Cmd + K`）**、应用内右键菜单与 `.log` 会话导出；海量日志刷屏下 `Ctrl+C` 依然迅速响应。
- **远端 `tmux` 自动检测与恢复**：连接后自动发现活跃或已分离的 `tmux` 会话，一键安全 `attach`。
- **生产环境护栏**：按主机配置环境色标（`PROD` / `STAGING` / `DEV` / `TEST`），在侧边栏、标签页与窗格标题醒目区分；支持连接自动启动命令、意外断线指数退避自动重连（保留命令草稿）、多行粘贴二次确认与活动会话关闭提醒。

### 2. Agent-TUI 智能补全、Shell 集成与可选 AI 草稿
- **双入口统一菜单与行内灰字（Ghost Text）**：
  - **终端光标跟随弹窗**：在终端敲击命令时于光标处自然弹出，遇到 `password:`、`passphrase` 或 `OTP` 等敏感提示行自动静默。
  - **键盘优先底部命令栏**：支持 `↑↓` 选择、`Tab` 补全、`→` 接受行内灰字，仅填入终端草稿而不自动执行。
- **四源融合候选**：
  - **44+ 套内置 CLI 规则**（Docker、Kubernetes、Helm、systemd、pm2、数据库、防火墙、网络诊断等），支持在设置中自定义 JSON 规则；
  - **远端实时路径补全**：直接解析绝对路径与相对路径；
  - **智能历史检索**：按频次与时间衰减排序，自动过滤敏感内容；
  - **可复用命令片段**：支持 `{{var}}` 占位符 `Tab` 跳转填写。
- **远端 Shell 集成（OSC 133 / OSC 633）**：实时显示上一条命令的退出状态胶囊，点击失败状态即可回填命令排查，设置页内置 Bash / Zsh 一键复制集成片段。
- **可选 `#` 自然语言 AI 命令草稿**：默认关闭，支持 OpenAI、DeepSeek、本地 Ollama 或任意 OpenAI 兼容端点；生成命令附带说明与静态风险等级（低 / 中 / 高），**仅进入草稿供人工审阅，绝不自动执行**。

### 3. 侧边栏实时服务器监控
- 复用当前 SSH 连接经独立 `exec` 通道轻量采样，零干扰交互终端（侧边栏隐藏或窗口切后台时自动暂停）：
  - **跨系统支持**：原生覆盖 Linux、macOS 与 FreeBSD；
  - **实时趋势折线与主机概览**：展示主机名、一键复制 IP、系统发行版、CPU 核数、运行时长及 CPU / 内存 / 网络吞吐实时趋势图；
  - **Docker 容器与后台服务**：同步列出运行中的容器与 `systemd` / OpenRC 服务，一键将 `docker logs -f`、`systemctl status` 或 `journalctl` 安全填入命令栏。

### 4. 双通道 SFTP 与内置远程代码编辑器
- **双通道隔离与并发传输**：在同一条 SSH 连接内分离目录浏览与大文件传输，支持原生拖放与 6 路并发递归上传/下载，大文件传输不阻塞路径补全。
- **暂停 / 断点续传与原子覆盖**：大文件传输支持随时暂停与断点续传，覆盖远端已有文件采用原子替换并保留原有 POSIX 权限。
- **终端目录自动跟随**：在终端执行 `cd` 后，文件面板自动切换至对应目录；支持符号链接目标展示、多列排序、按主机持久化目录书签、多选批量下载 / 改权 / 删除及可视化 `rwx` + 八进制权限编辑。
- **内置远程代码编辑器**：支持 19 种常见运维与编程语言语法高亮（Shell、Nginx、Dockerfile、YAML、JSON、TOML、INI/`.env`/systemd、JS/TS、Python、Rust、Go、SQL、HTML、CSS、XML、Markdown、Diff 等），支持查找替换、代码折叠、明暗主题同步与 `Ctrl/Cmd + S` 原子保存。

### 5. 零明文安全模型、端口转发与代理隧道
- **零明文凭据存储**：密码、私钥、口令、代理凭据与 AI API Key 仅保存于系统原生安全存储（Windows Credential Manager / macOS Keychain / Linux Secret Service）；无桌面密钥环环境自动启用主密码保护的 **Argon2id + AES-256-GCM** 加密保险库并支持空闲自动锁定。
- **TOFU 与主机指纹保护**：首次连接在发送任何凭据前展示服务端 SHA-256 指纹；密钥变更立即硬阻断认证，并内置 `known_hosts` 可视化管理。
- **全形态认证与安全迁移**：支持密码、多轮交互式 2FA（`keyboard-interactive` / OTP / PAM）、Ed25519 / ECDSA / RSA 私钥、本机 SSH Agent、一键导入 `~/.ssh/config`（支持递归 `Include` 与 `ProxyJump` 自动关联）以及加密配置备份包。
- **SSH 端口转发工作台（`-L` / `-R` / `-D`）**：可视化管理本地转发、远程转发与动态 SOCKS5 代理，实时显示连接数、收发流量与故障诊断提示，支持主机规则持久化及断线自动清理。
- **多级 `ProxyJump` 与代理直连**：支持最多 5 跳链式跳板机（逐跳验证指纹），以及经 SOCKS5 / HTTP `CONNECT` 代理建立连接。

### 6. 原生 Android 移动客户端
- 专为 **Android 10+（ARM64）** 手机与平板打造，完整保留 SSH 终端与 SFTP 核心能力。
- 提供粘滞 `Ctrl` / `Esc` / `Tab` / 方向键辅助键栏、全面屏安全区与软键盘联动适配、系统文件流式传输、弱网重连草稿保护、前台连接保活与 SHA-256 校验的应用内更新。

---

## 下载与安装

- **官方网站（云端高速直链）**：[https://termpulse.yanghyy.com](https://termpulse.yanghyy.com)
- **GitHub Releases**：[https://github.com/pppolf/TermPulse/releases/latest](https://github.com/pppolf/TermPulse/releases/latest)

| 平台 | 推荐安装包 | 应用内签名自动更新 |
| --- | --- | --- |
| **Windows (x64)** | `TermPulse_*_x64-setup.exe` / `.msi` | ✅ |
| **macOS (Apple Silicon)** | `TermPulse_*_aarch64.dmg` | ✅ |
| **macOS (Intel)** | `TermPulse_*_x64.dmg` | ✅ |
| **Linux (x64)** | `TermPulse_*_amd64.AppImage` / `.deb` | ✅（AppImage） |
| **Android (ARM64)** | `TermPulse_*_android_arm64.apk`（Android 10+） | ✅（SHA-256 校验） |

### macOS 首次启动教程

开源社区版暂未购买 Apple 付费公证证书，首次打开时 macOS Gatekeeper 可能会提示 **“APP 已损坏 / 已被修改”** 或 **“无法验证开发者”**（并非安装包异常）。按以下 3 步操作一次即可正常运行：

1. 打开 `.dmg` 后，将 `TermPulse.app` 拖入 `/Applications`（请勿直接在 `.dmg` 窗口内运行）。
2. 打开「终端（Terminal）」，执行以下命令解除隔离属性：
   ```bash
   xattr -cr /Applications/TermPulse.app
   ```
3. 从「应用程序」正常打开 `TermPulse`。

<details>
<summary>执行后仍打不开？常见排查方案</summary>

- **提示 `Permission denied`**：在命令前加 `sudo` 执行：
  ```bash
  sudo xattr -cr /Applications/TermPulse.app
  ```
- **仍提示签名无效**：执行一次本地临时重签后再打开：
  ```bash
  codesign --force --deep --sign - /Applications/TermPulse.app
  ```
- **提示“无法验证开发者”**：打开「系统设置 → 隐私与安全性」，在底部点击「仍要打开」。
- **确认芯片架构**：Apple 芯片（M1–M4）请下载 `aarch64.dmg`，Intel 机型请下载 `x64.dmg`。

</details>

### Linux 快速运行

```bash
chmod +x TermPulse_*_amd64.AppImage
./TermPulse_*_amd64.AppImage
```

Debian / Ubuntu 用户也可使用 `sudo dpkg -i TermPulse_*_amd64.deb` 安装。

### 自动更新机制

TermPulse 内置安全校验的应用内更新（云端镜像与 GitHub Releases 双源兜底）：桌面端安装前严格校验 Minisign 公钥签名，Android 端实时校验 APK 的 SHA-256 与签名证书一致性。

---

## 桌面端快捷键

| 操作 | Windows / Linux | macOS |
| --- | --- | --- |
| 打开全局命令面板（会话 / 主机 / 片段 / 操作） | `Ctrl + K` | `Cmd + K` |
| 打开 / 聚焦底部命令栏 | `Ctrl + /` | `Cmd + /` |
| 终端字号放大 / 缩小 / 重置 | `Ctrl + = / - / 0` | `Cmd + = / - / 0` |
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

## 安全、隐私与代码签名政策

- **安全披露政策**：安全架构说明与漏洞私密报告渠道见 [SECURITY.md](SECURITY.md)。
- **代码签名与隐私政策**：详见 [CODE_SIGNING_POLICY.md](CODE_SIGNING_POLICY.md)。TermPulse 零遥测、无埋点，除用户主动发起的连接与更新检查外不会向任何外部网络传输数据。

---

## 开源协议

本项目基于 [MIT License](LICENSE) 开源。欢迎提交 Issue 与 Pull Request！
