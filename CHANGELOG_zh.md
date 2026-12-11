# 更新日志

本文档记录 **TermPulse** 所有重要版本的更新内容。

## [Unreleased]

## [1.3.3] - 2026-12-11

全面安全加固版本：修复 SFTP 下载路径穿越风险，升级 v2 加密信封与 AAD 元数据认证，优化混合凭据库一致性，强化更新器防降级与 WebView CSP 隔离，增加 AI 接口公网明文 HTTP 拦截，并启用应用内双语更新日志自动匹配。

### 安全加固
- **SFTP 下载路径穿越防护（`crates/ssh-core/src/sftp/`、`src-tauri/src/commands/sftp.rs`、`src/utils/sftpPath.ts`、`FilePanel.vue`）**：在远端目录列表、递归目录下载（根目录 `canonicalize()` 边界校验 + 深度与条目数上限 + 拒绝本地符号链接写入）、默认下载路径净化以及前端批量/目录下载入口全面拦截 `.`、`..`、`/`、`\`、控制字符、盘符前缀与 Windows 保留设备名等危险文件名。
- **v2 加密信封 AAD 认证与主密码增强（`crates/ssh-core/src/crypto/mod.rs`、`crates/ssh-core/src/secret/mod.rs`、`VaultUnlockModal.vue`）**：新写入的加密保险库与导出备份包升级为 `version: 2`，显式记录 Argon2id 参数（`32 MiB`、`t=3`、`p=1`）并校验安全上下界，将信封全部元数据绑定至 AES-256-GCM AAD 防篡改，同时完整向下兼容旧版 `version: 1` 保险库与备份包解密；新建/修改保险库主密码最短长度由 6 位提升至 10 位并新增实时强度条提示（不影响老用户正常解锁）。
- **混合凭据库状态与防遮蔽修复（`crates/ssh-core/src/secret/mod.rs`、`SettingsModal.vue`）**：修复 `HybridSecretStore::status()` 无法准确上报 `"hybrid-keyring-vault"` 混合模式的问题并展示保险库条目计数；区分单条写入超限（如 Windows Credential Manager 保存 RSA-4096 私钥超限）与系统 Keyring 服务不可用，回退写入时清理主库同名旧值防止读取遮蔽。
- **更新器防降级与 WebView CSP 收紧（`src-tauri/tauri.conf.json`、`src-tauri/tauri.ios.conf.json`）**：显式开启 `requireSignedVersion: true` 与 `allowDowngrades: false`，确保更新版本号与 Minisign 签名受信任注释密码学绑定；从桌面端与 Android 默认 CSP `connect-src` 中移除外部更新域名（iOS 回退配置独立保留在 `tauri.ios.conf.json`）。
- **AI 接口公网明文 HTTP 拦截（`crates/ssh-core/src/ai/mod.rs`、`SettingsModal.vue`）**：公网 AI 接口强制使用 `https://` 并禁止 URL 内嵌凭据，同时继续放行本机回环与私网/局域网 `http://` 自建模型（如内网 Ollama / vLLM），并在设置页展示明文风险提示。

### 更新体验与下载门户
- **按客户端语言匹配双语更新日志（`UpdateModal.vue`、`src/utils/markdown.ts`、`CHANGELOG_zh.md`）**：应用内更新弹窗根据当前界面语言自动展示对应的简体中文或英文更新说明。
- **门户安全元数据与验签指引（`site/.well-known/security.txt`、`site/index.html`、`site/app.js`）**：新增 RFC 9116 `security.txt`，并在下载页公开官方 Minisign 公钥指纹（`CA902DB7B4B54102`）与可一键复制的 SHA-256 / Minisign 校验命令。

## [1.3.2] - 2026-12-11

新增 NVIDIA 与 AMD Linux 服务器/容器的实时 GPU 显卡监控，并为应用内更新弹窗支持安全的 Markdown 渲染。

### 实时 GPU 监控与更新弹窗优化
- **实时 GPU 显卡监控（`crates/ssh-core/src/telemetry/mod.rs`、`ServerMonitorPanel.vue`、`HostSidebar.vue`、`sparkline.ts`）**：新增免 root 权限的远程 GPU 采集，支持通过 `nvidia-smi`（兼容 CUDA Docker 容器中的 `/usr/local/nvidia/bin/nvidia-smi` 路径、2 秒超时防卡死，以及 MIG/vGPU 场景下 `[N/A]` / `[Not Supported]` 字段的优雅降级）采集 NVIDIA 显卡，并在无 `nvidia-smi` 时自动回退读取 Linux `amdgpu` sysfs（`/sys/class/drm/card*/device/`）。界面自适应单卡与多卡布局，展示核心利用率实时折线图、显存用量条、温度/功耗状态标签、一键填入 `nvidia-smi` / `rocm-smi` 查看命令以及侧边栏紧凑 GPU 指标（无显卡服务器自动隐藏）。
- **更新说明 Markdown 安全渲染（`src/utils/markdown.ts`、`UpdateModal.vue`）**：将更新弹窗中的纯文本 `<pre>` 替换为零依赖、防 XSS 的安全 Markdown 渲染器，支持标题、嵌套有序/无序列表、行内代码、代码块、引用块与外链；严格转义原始 HTML，仅放行 `http://` 与 `https://` 协议，并通过 `openExternalUrl()` 在桌面端与 Android 系统浏览器中安全打开链接。

## [1.3.1] - 2026-12-10

全面焕新 TermPulse 终端脉搏品牌图标（覆盖桌面端、移动端、下载门户与应用内界面），并修复 Windows、Android 与网页端升级时的图标缓存刷新问题。

### 品牌图标焕新与升级图标同步
- **无损矢量图标套件（`src-tauri/icons/`、`site/`、`public/`）**：将旧版绿框终端图标替换为全新深海蓝底青紫渐变 `>_` 心跳脉搏徽标，覆盖桌面端（`icon.ico`、`icon.icns`、PNG、Windows Store 图标）、iOS（`AppIcon-*.png`）、Android（传统图标、圆形图标、自适应前景/背景、Material You 单色图标及状态栏单色矢量通知图标 `ic_stat_termpulse.xml`）与网页/下载门户（`logo.png`、`favicon.svg`、`favicon.png`、`apple-touch-icon.png`）。
- **Android APK 图标覆盖同步（`mobile/android/apply-android-overlay.mjs`、`mobile/android/KeepAliveService.kt`）**：CI 构建时自动将 `src-tauri/icons/android/` 同步至生成的 Android 工程资源目录，配置 `android:roundIcon` 与 `#0D111A` 深色自适应背景，并将前台保活通知图标切换为单色矢量 `R.drawable.ic_stat_termpulse`，确保 Android 原地覆盖升级后桌面与状态栏图标立即更新。
- **Windows 系统图标缓存刷新（`src-tauri/windows/hooks.nsh`、`src-tauri/tauri.conf.json`）**：新增 NSIS 安装/卸载后钩子调用 `shell32.dll::SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_FLUSH, ...)`，应用内自动更新后立即刷新资源管理器、桌面、开始菜单与任务栏图标。
- **应用内品牌徽标与门户缓存刷新（`BrandMark.vue`、`App.vue`、`MobileTopBar.vue`、`deploy-site.yml`）**：桌面顶栏、欢迎页、移动端顶栏与 HTML favicon 统一采用新 SVG 徽标，并在门户部署工作流中为图标与静态资源追加版本号以即时失效浏览器与 CDN 缓存。

## [1.3.0] - 2026-12-09

全面支持中英文双语国际化（i18n）、系统语言自动识别（非中文环境默认英文）以及桌面端与移动端无刷新即时切换语言。

### 国际化与语言初始化
- **系统语言自动识别（`crates/ssh-core/src/lib.rs`、`src-tauri/src/lib.rs`、`src/i18n/locale.ts`）**：新增 POSIX / GNU gettext 环境变量语言探测（`LC_ALL` → `LANGUAGE` → `LC_MESSAGES` → `LANG`，忽略 `C`/`POSIX`），结合 `navigator.languages` 与 `index.html` 首次渲染前 `<html lang>` 初始化。非中文环境默认使用 **English (`en`)**，中文环境自动启用 **简体中文 (`zh-CN`)**。
- **即时持久化语言切换（`src/i18n/`、`SettingsModal.vue`、`App.vue`、`MobileSessionSheet.vue`）**：在「设置 → 外观与语言」提供「跟随系统 / English / 简体中文」选项，并在桌面顶栏新增 `EN / 中文` 一键切换、命令面板（`Ctrl/Cmd+K`）语言命令与移动端快捷切换。偏好自动持久化并实时生效，不中断当前 SSH / SFTP 会话。
- **全量双语界面、补全与安装包元数据（`en.ts`、`zh-CN.ts`、`tauri.conf.json`）**：完成全部 Store、API、补全规则/标签、弹窗、终端/SFTP/编辑器/移动端组件及 Rust 运行时消息双语化，并新增语言规范化与双语字典键名一致性单元测试（`src/i18n/i18n.spec.ts`）。

## [1.2.2] - 2026-12-03

启用 Android 长期固定发布签名、安装前 APK 证书兼容性校验以及一次性升级迁移引导。

### Android 发布签名与升级可靠性
- **CI 强制固定签名（`release-desktop.yml`、`build-mobile.yml`）**：移除正式发布流程中的临时密钥库回退逻辑，新增签名密钥库/别名预检与可选 `ANDROID_CERT_SHA256` 证书指纹锁定，并通过 `apksigner verify` 校验签名证书一致性。
- **安装前 APK 签名兼容校验（`AndroidUpdater.kt`、`updater.ts`、`UpdateModal.vue`）**：在调用系统 `PackageInstaller` 前比对已安装应用与新 APK 的签名证书（支持 v3 轮换链），遇 `signature_mismatch` 时给出加密备份与浏览器直装引导，避免系统安装器静默失败。
- **一次性迁移指引（`site/index.html`、`README.md`、`release-desktop.yml`）**：补充从 `v1.2.1` 及更早版本迁移至固定签名 `v1.2.2+` 的导出/卸载/重装说明。

## [1.2.1] - 2026-12-01

增强端口转发失败诊断、错误提示、保存并启动容错，以及 macOS 首次启动引导。

### 端口转发与诊断
- **逐条隧道失败诊断（`forward.rs`、`PortForwardsModal.vue`）**：在活动本地（`-L`）、远程（`-R`）与动态 SOCKS5（`-D`）隧道中记录 `failedConnections` 与 `lastError`，在隧道卡片内直接展示失败次数与最近错误（下次连接成功后自动清除）。
- **可操作错误提示（`forwards.ts`、`PortForwardsModal.vue`）**：针对远程端口拒绝、本地端口冲突、`AdministrativelyProhibited` / `PermitOpen` 与 `ConnectFailed` 提供针对性排查提示。
- **保存并启动部分失败容错（`PortForwardsModal.vue`）**：持久化成功但隧道启动失败时保持表单绑定并刷新已保存列表，避免重复创建规则。

### 文档与下载门户
- **macOS 首次启动教程（`README.md`、`site/`、`release-desktop.yml`）**：补充 Gatekeeper 隔离属性解除命令（`xattr -cr`）、故障排查折叠面板与一键复制按钮。

## [1.2.0] - 2026-12-01

面向 **Windows**、**macOS（Apple Silicon 与 Intel）**、**Linux** 与 **Android** 的重磅效率与安全升级，涵盖 Shell 集成、可选 AI 命令草稿、实时监控趋势图、SFTP 增强与安全加固。

### Shell 集成、AI 草稿与智能补全
- **远程 Shell 集成（OSC 133 / OSC 633）与幽灵补全（`shellIntegration.ts`、`TerminalView.vue`、`CommandBar.vue`）**：原生解析 OSC 133 与 OSC 633 标记，命令栏展示上条命令退出码（点击失败码可一键回填），支持行内幽灵补全预览（右方向键采纳草稿，不自动执行）及设置页 Bash/Zsh 集成片段一键复制。
- **可选 AI 自然语言命令草稿（`# <需求描述>`）**：纯 Rust 提示词构建与静态风险评估引擎（`crates/ssh-core/src/ai/mod.rs`）及桌面端 OpenAI 兼容客户端，API Key 仅保存在 Rust 安全凭据库，生成结果仅填入命令栏草稿并附带低/中/高风险提示供人工确认。
- **内置补全规则扩容（22 → 44 款常用工具）**：新增 `pm2`、`supervisorctl`、`apt`、`dnf`、`ufw`、`firewall-cmd`、`iptables`、`helm`、`mysql`、`psql`、`redis-cli`、`crontab`、`certbot`、`screen`、`cargo`、`pnpm`、`python3`、`du`、`lsof`、`ip`、`dig`、`df` 等声明式补全。

### 终端、`tmux`、监控、SFTP 与主机管理增强
- **远程 `tmux` 自动发现与恢复（`tmux.rs`、`TmuxBanner.vue`）**：连接后通过独立 `exec` 通道探测已有 `tmux` 会话并弹出顶部条幅，支持安全一键 `attach`。
- **主机配置增强（`0003_host_enhancements.sql`）**：新增 `startup_command`（连接后启动命令）、`env_color`（`PROD` / `STAGING` / `DEV` / `TEST` 环境标签）与 `auto_reconnect`（异常断线指数退避自动重连 `2s → 4s → 8s`）。
- **桌面效率与安全保护**：新增全局命令面板（`Ctrl/Cmd+K`）、终端可点击链接、实时字号缩放（`Ctrl/Cmd+=/−/0`）与活跃会话/传输关闭确认保护。
- **SFTP 工作区升级（`FilePanel.vue`、`crates/ssh-core/src/sftp/`）**：支持软链接目标解析、修改时间列、列头排序与按主机持久化的常用目录书签。
- **实时监控折线图、Docker 与 macOS/BSD 支持（`telemetry/mod.rs`、`ServerMonitorPanel.vue`）**：新增 CPU / 内存 / 网络 SVG 实时趋势图、运行中 Docker 容器发现与一键填入日志/Shell 命令，并兼容 macOS 与 FreeBSD 远程采集。

### 安全与稳定性修复
- **记住凭据时保留代理配置与密码**：修复 `AuthPromptModal` 记住密码/密钥时意外清空 `proxy_json` 或代理密码的问题。
- **Android 前台保活服务生命周期**：按活跃 SSH 会话数自动启停 `KeepAliveService`，兼容 Android 13+ 通知权限与 Android 15 超时处理。
- **后台自动暂停监控轮询**：侧栏收起、切换至主机列表或窗口退到后台时自动暂停遥测采样。
- **严格桌面 CSP 与安全库空闲自动锁定**：在 `tauri.conf.json` 启用严格 CSP，并新增可配置的本地安全库自动锁定超时（默认 15 分钟）。

## [1.1.2] - 2026-12-01

Android 应用内 APK 自动更新版本。

### Android 自动更新
- **原生 Android APK 更新器（`AndroidUpdater.kt`）**：后台拉取云端 `downloads.json`（结合 `latest.json` 更新说明与 GitHub Releases API 回退），经白名单 HTTPS 流式下载 ARM64 APK 并展示实时进度，安装前执行 **SHA-256** 完整性校验、引导授权未知来源安装权限并调起系统安装器。
- **跨平台更新 Store 与界面（`updater.ts`、`UpdateModal.vue`、`SettingsModal.vue`、`MobileTopBar.vue`）**：移动端绕过桌面专用的 `tauri-plugin-updater`，并在移动顶栏与更新弹窗中展示安装包大小、SHA-256 状态、权限引导与浏览器下载兜底。

## [1.1.1] - 2026-12-01

Android 移动端布局适配与原生 WebView 沉浸式安全区修复版本。

### Android 与移动端修复
- **原生安全区、输入法键盘与字号锁定（`MainActivity.kt`）**：通过 `WindowInsetsCompat` 精准适配状态栏、导航手势栏、刘海与软键盘高度，锁定 WebView `textZoom = 100`，同步暗/亮色系统栏样式。
- **手机横屏与响应式布局优化**：完善 `(pointer: coarse) and (max-height: 540px)` 横屏移动端识别，优化远程代码编辑器全屏抽屉、SFTP 工具栏/面包屑、传输队列、实时监控触控操作按钮以及全部弹窗在窄屏设备上的排布与触控面积。

## [1.1.0] - 2026-12-01

面向 **Windows**、**macOS（Apple Silicon 与 Intel）** 与 **Linux** 的桌面生产力与安全大版本。

### 安全与认证
- **交互式双因素认证（2FA / Keyboard-Interactive / PAM / OTP）**：支持多轮 RFC 4256 交互认证与公钥/密码后的二次验证（`KbdInteractiveModal`）。
- **主口令保护的本地安全库**：升级 `HybridSecretStore` 与 `ManagedVaultSecretStore`（Argon2id + AES-256-GCM），支持主口令解锁、锁定、轮换与旧版安全库自动迁移。
- **主机指纹管理（`known_hosts`）**：在设置中提供 `KnownHostsModal` 查看、复制 SHA256 指纹与移除过期主机密钥。

### 桌面生产力与 SFTP
- **SFTP 大文件断点续传、多选批量操作与 CodeMirror 6 在线编辑器**：支持 `.part` 断点续传（暂停/恢复/放弃）、批量下载/改权限/删除，以及支持 18+ 语言高亮与查找替换的 CodeMirror 6 远程编辑器。
- **SSH 端口转发管理（`-L` / `-R` / `-D`）与 SOCKS5/HTTP 代理隧道**：内置零依赖代理隧道与完整端口转发引擎，支持连接数/流量统计与断线自动清理。
- **终端分屏与多窗格广播输入**：支持最多 8 窗格二叉树分屏、拖拽与键盘导航，以及自动保护非聚焦全屏程序（`vim`/`top`）的安全广播输入。
- **应用内右键菜单、SFTP 权限编辑器（`chmod`）、会话日志导出与 `~/.ssh/config` 增强导入（支持 `ProxyJump` 与 `Include`）**。

## [1.0.0] - 2026-12-01

首个正式开源桌面版本，支持 **Windows**、**macOS（Apple Silicon 与 Intel）** 与 **Linux**。

### 核心亮点
- **高性能多标签 SSH 终端**：基于 Rust（`russh` / `tokio`）与 `@xterm/xterm 6`，支持按需 WebGL 加速、协议级输出背压、多行粘贴安全确认与全屏程序保护。
- **Agent-TUI 智能命令补全**：光标行内与命令栏统一 TUI 补全菜单，融合内置命令规则、脱敏命令历史、可复用片段（`{{var}}`）与远程 SFTP 路径实时补全。
- **实时服务器监控与后台服务发现**：通过独立 SSH `exec` 通道实时采集 CPU、负载、内存/Swap、磁盘、网络与运行中服务（`systemd` / OpenRC / `ps`），不影响终端交互。
- **高速双通道 SFTP 与在线远程文件编辑器**：元数据与文件传输双通道隔离，支持 6 并发目录传输、拖放上传、原子替换与终端目录自动跟随。
- **零明文安全架构与多跳 `ProxyJump`**：严格 TOFU 主机指纹校验、系统级安全凭据库与最多 5 跳链式跳板机支持。
- **签名校验云端自动更新**：内置 Minisign 签名校验、云端镜像 + GitHub Releases 双源回退与一键下载重启安装。
