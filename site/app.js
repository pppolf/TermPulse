const GITHUB_REPO = "pppolf/TermPulse";
const LOCAL_MANIFEST_URL = "./releases/downloads.json";
const LOCAL_REPO_STATS_URL = "./repo-stats.json";
const GITHUB_LATEST_API = `https://api.github.com/repos/${GITHUB_REPO}/releases/latest`;
const GITHUB_REPO_API = `https://api.github.com/repos/${GITHUB_REPO}`;
const GITHUB_STATS_CACHE_KEY = "tp-gh-stats-v1";
const GITHUB_STATS_TTL_MS = 5 * 60 * 1000;
const GITHUB_RATE_LIMIT_COOLDOWN_MS = 15 * 60 * 1000;
const GITHUB_RELEASES_PAGE = `https://github.com/${GITHUB_REPO}/releases`;
const GITHUB_ACTIONS_PAGE = `https://github.com/${GITHUB_REPO}/actions`;

const CHAPTERS = ["terminal", "telemetry", "completion", "sftp", "forwards", "mobile"];
const PROMO_CHAPTER_TIMES = {
  zh: {
    terminal: { sec: 1.9, label: "0:02" },
    telemetry: { sec: 11.2, label: "0:11" },
    completion: { sec: 19.8, label: "0:20" },
    sftp: { sec: 33.6, label: "0:34" },
    forwards: { sec: 44.7, label: "0:45" },
    mobile: { sec: 54.6, label: "0:55" },
  },
  en: {
    terminal: { sec: 1.9, label: "0:02" },
    telemetry: { sec: 11.2, label: "0:11" },
    completion: { sec: 19.8, label: "0:20" },
    sftp: { sec: 35.0, label: "0:35" },
    forwards: { sec: 46.1, label: "0:46" },
    mobile: { sec: 56.0, label: "0:56" },
  },
};
const PALETTE_LABELS = {
  slate: "Slate",
  dracula: "Dracula",
  nord: "Nord",
  onedark: "One Dark",
  solarized: "Solarized Light",
};

const I18N = {
  "zh-CN": {
    "meta.title": "TermPulse — 跨平台开源 SSH 终端、实时服务器监控与高速 SFTP 工作台",
    "nav.highlights": "特性",
    "nav.features": "对比",
    "nav.security": "安全与 AI",
    "nav.download": "下载",
    "nav.guide": "安装指南",
    "nav.faq": "常见问题",
    "nav.search": "快速跳转",
    "nav.downloadCta": "下载",
    "theme.system": "跟随系统",
    "theme.light": "浅色模式",
    "theme.dark": "深色模式",
    "hero.title": "快速、现代、一体化的<br />跨平台 SSH 终端工作台",
    "hero.badgeLeft": "终端、监控与 SFTP 合一",
    "hero.badgeRight": "直达任意主机、会话与命令片段",
    "hero.lead":
      "基于 Rust 原生驱动的桌面与移动端 SSH 工作台。多窗格分屏、Agent-TUI 智能补全、实时服务器脉搏与双通道 SFTP，全部装进一个流畅克制的窗口里。",
    "hero.ctaPrimary": "下载 TermPulse",
    "hero.ctaVideo": "观看 65 秒完整宣传片",
    "hero.ctaSecondary": "全部平台与校验值",
    "hero.metaDate": "官方云端直链 · 内置签名自动更新",
    "hero.metaReleases": "查看发布记录 →",
    "hero.metaSpecs": "Windows 10/11 · macOS (Apple Silicon & Intel) · Linux · Android · 开源 MIT",
    "stage.playing": "自动演示中，点击下方标签随时切换",
    "stage.paused": "演示已暂停，可直接点击切换各功能视图",
    "stage.pause": "暂停演示",
    "stage.play": "播放演示",
    "stage.fullscreen": "全屏预览",
    "stage.exitFs": "退出全屏 Esc",
    "stage.chTerminal": "分屏终端",
    "stage.chCompletion": "补全与 AI",
    "stage.chTelemetry": "实时监控",
    "stage.chSftp": "双通道 SFTP",
    "stage.chForwards": "转发与安全",
    "stage.chMobile": "Android 移动版",
    "mock.hosts": "主机工作区",
    "mock.tmuxText": "检测到远端 tmux 会话：deploy-watch（2 窗口，已分离）",
    "mock.tmuxBtn": "一键安全 Attach",
    "mock.backpressure": "# Ctrl+C < 1s 响应 · 16ms 输出合并背压保护",
    "mock.tuiComment": "# 四源融合候选（规则 + 远端 SFTP 路径 + 历史 + 收藏），补全与执行严格解耦",
    "mock.tuiHead": "Agent-TUI · 44+ 内置 CLI 规范",
    "mock.tuiHint": "↑↓ 选择 · Tab 补全 · → 接受灰字 · Esc 收起",
    "mock.tagRule": "规则",
    "mock.tagPath": "路径",
    "mock.tagHist": "历史",
    "mock.tagSnip": "收藏",
    "mock.tuiD1": "实时跟踪服务日志",
    "mock.tuiD2": "SFTP-Meta 实时路径",
    "mock.tuiD3": "2 小时前 · 14 次",
    "mock.tuiD4": "Tab 占位符跳转",
    "mock.cmdbarNote": "底部命令栏：Enter 仅填入草稿，绝不误发回车",
    "mock.telFoot": "独立 SSH exec 通道采集 · 零干扰交互 PTY · 支持 Linux / macOS / FreeBSD",
    "mock.telSvcTitle": "Docker 容器与后台服务",
    "mock.telSvcHint": "一键安全填入命令栏",
    "mock.sftpSync": "CWD 自动同步",
    "mock.sftpName": "名称",
    "mock.sftpSize": "大小",
    "mock.sftpPerm": "权限",
    "mock.sftpXfer": "⬆ 上传 dist/assets（6 路并发 · 可暂停续传）",
    "mock.sftpSave": "Ctrl+S 原子保存",
    "mock.fwdL": "-L 本地转发",
    "mock.fwdD": "-D 动态 SOCKS5",
    "mock.fwdR": "-R 远程转发",
    "mock.fwdActive": "● 运行中",
    "mock.fwdLDesc": "PostgreSQL 内网库 · 3 活跃连接 · 14.8 MB",
    "mock.fwdDDesc": "内网服务代理 · 12 活跃连接 · 82.4 MB",
    "mock.fwdRDesc": "Webhook 联调 · 自动随会话清理",
    "mock.hopLocal": "💻 本机客户端",
    "mock.mobileTitle": "专为触屏打造的 Android ARM64 原生客户端",
    "mock.mobileDesc":
      "保留完整终端交互与 SFTP 能力，并针对手机和平板深度适配：Edge-to-Edge 安全区与软键盘联动、粘滞 Ctrl / Esc 辅助键栏、系统文件管理器流式传输、弱网重连草稿保护与后台保活。",
    "stats.p1Label": "跨平台覆盖",
    "stats.p1Cap": "Windows · macOS · Linux · Android",
    "stats.p2Label": "内置补全规则",
    "stats.p2Cap": "Docker · K8s · systemd · 数据库等",
    "stats.p3Label": "在线语法高亮",
    "stats.p3Cap": "CodeMirror 6 远程编辑器模式",
    "stats.p4Label": "明文凭据落盘",
    "stats.p4Cap": "系统密钥链 + Argon2id 加密保险库",
    "video.title": "65 秒全功能实机巡礼：鼠标跟随、聚焦与配乐演示",
    "video.sub":
      "完整串联 TermPulse 六大核心模块——分屏终端与 tmux 恢复、NVIDIA RTX GPU 与 Docker 监控、四源补全与 AI 护栏、双通道 SFTP 与 CodeMirror 6、-L/-R/-D 端口转发与零明文密钥库、以及原生 Android ARM64 客户端。",
    "video.playLabel": "播放 65s 全功能配乐宣传片",
    "video.playAria": "播放 65 秒全功能宣传片",
    "video.ch1": "分屏 · tmux · Ctrl+K",
    "video.ch2": "GPU 与 Docker 监控",
    "video.ch3": "四源补全与 AI 护栏",
    "video.ch4": "SFTP 与 CodeMirror 6",
    "video.ch5": "端口转发与零明文安全",
    "video.ch6": "Android ARM64 客户端",
    "video.specNote": "1280×720 · 30fps H.264 + AAC 配乐音效 · 自动随页面语言切换中英文实机版本",
    "video.directLink": "下载 / 独立窗口打开 MP4 →",
    "intro.lead": "为高频服务器运维而生的 SSH 工作台。",
    "intro.body":
      "不必在终端、SFTP 客户端、服务器监控面板与本地编辑器之间反复切换；多窗格分屏、智能补全、实时脉搏与在线编辑，全部融进一条复用的 SSH 连接。",
    "highlights.title": "现代、流畅、原生顺手",
    "highlights.sub": "Rust 底层传输与按需 WebGL GPU 加速相结合，海量日志刷屏下依然保持毫秒级交互响应。",
    "highlights.c1Title": "连续流动的实时服务器脉搏",
    "highlights.c1Desc":
      "经由独立 SSH exec 通道轻量采样（4s 超时、面板隐藏自动暂停），CPU、内存与网络吞吐曲线在侧边栏平滑流动，绝不干扰交互 PTY。",
    "highlights.c2Title": "5 套终端配色，明暗即时同步",
    "highlights.c2Desc":
      "支持深色 / 浅色 / 跟随系统外观与中英文无损切换。点击下方色盘即可实时预览每套终端配色效果。",
    "highlights.c3Title": "键盘优先，效率触手可及",
    "highlights.c3Desc":
      "递归二叉树最多 8 窗格分屏、几何方向焦点切换、全局命令面板与安全广播输入，不抢占 Shell 原生 Ctrl+W。",
    "highlights.k1": "命令面板",
    "highlights.k2": "窗格焦点",
    "highlights.k3": "原子保存",
    "highlights.c4Title": "单条 SSH 连接，四通道隔离复用",
    "highlights.c4Desc":
      "交互终端、SFTP 元数据浏览、6 路并发文件传输与实时监控共享同一条加密 TCP 连接，大文件传输绝不阻塞命令补全。",
    "highlights.p1": "加密传输",
    "highlights.p2": "交互 PTY",
    "highlights.p2s": "16ms 合并背压",
    "highlights.p3": "双通道 SFTP",
    "highlights.p3s": "Meta + 6路并发",
    "highlights.p4": "独立监控",
    "highlights.p4s": "Exec 零干扰",
    "features.title": "信息丰富，一站式顺手",
    "features.sub": "日常需要另开 3–4 个工具拼凑的运维动作，在 TermPulse 里原生整合，开箱即用。",
    "features.thNeed": "日常运维需求",
    "features.thOld": "传统组合方案",
    "features.viewDemo": "在演示中查看 ↑",
    "features.r1n": "多主机分屏与批量输入",
    "features.r1t": "最多 8 窗格自由分屏、单窗格缩放与安全广播输入（自动跳过 vim/top 全屏窗格）",
    "features.r1o": "窗口散落或广播误输入到 vim 导致文件损坏",
    "features.r2n": "命令补全与防误回车",
    "features.r2t": "规则/路径/历史/收藏四源合一 TUI 弹窗与 Ghost Text，密码提示自动静默，绝不误发回车",
    "features.r2o": "依赖远端配置补全插件，跨服务器体验割裂",
    "features.r3n": "实时负载与容器排查",
    "features.r3t": "连接即显 CPU/内存/网络趋势图、运行中 Docker 容器与系统服务，一键安全填入日志命令",
    "features.r3o": "反复手敲 htop、df、docker ps 与 journalctl",
    "features.r4n": "跟随 cd 传大目录与改配置",
    "features.r4t": "终端 cd 自动同步 SFTP 目录；6 路并发传输 + 暂停断点续传 + CodeMirror 6 远程高亮原子保存",
    "features.r4o": "另开独立 SFTP 工具手动寻路，下载修改后再覆盖",
    "features.r5n": "端口转发与多级跳板机",
    "features.r5t": "可视化管理 -L / -R / -D 隧道与实时流量诊断，支持最多 5 跳 ProxyJump 及 SOCKS5/HTTP 代理",
    "features.r5o": "手记复杂命令行参数，报错原因难定位",
    "features.r6n": "生产环境防误操作与恢复",
    "features.r6t": "PROD 醒目环境色标、多行粘贴二次确认、断线指数退避自动重连与远端 tmux 一键恢复",
    "features.r6o": "多个终端标签难以分辨生产/测试环境",
    "features.r7n": "随时随地移动端应急",
    "features.r7t": "原生 Android ARM64 客户端，粘滞辅助键栏、软键盘安全区适配、弱网草稿保护与后台保活",
    "features.r7o": "仅支持桌面端，或移动端体验简陋",
    "sandbox.title": "试试 Agent-TUI 补全",
    "sandbox.desc": "点击下方命令前缀，预览四源融合候选（规则 / 路径 / 历史 / 收藏）。",
    "sandbox.foot": "遇到 password: / passphrase / OTP 提示时自动静默，Tab 仅补全草稿，绝不自动执行。",
    "security.title": "零明文安全模型，与克制的 AI 草稿",
    "security.sub":
      "凭据绝不明文落盘；可选 AI 能力默认关闭，支持本地 Ollama 与兼容接口，生成命令永远仅作草稿供人工审阅。",
    "security.aiTitle": "用 # 描述需求，生成可审阅命令草稿",
    "security.aiDesc":
      "兼容 OpenAI、DeepSeek、本地 Ollama 或任意 OpenAI 兼容端点，附带中文/英文解释与静态危险等级评估。",
    "security.aiWinTitle": "命令栏 · AI 草稿预览",
    "security.aiRiskTitle": "TermPulse · 静态风险检测",
    "security.aiNeverRun": "✓ 仅填入命令栏草稿，人工确认后再按回车执行",
    "security.p1": "排查 80 端口占用",
    "security.p2": "查看异常退出容器日志",
    "security.p3": "找出 /var/log 体积前 10 文件",
    "security.guardTitle": "默认安全，零明文落盘",
    "security.g1t": "系统原生密钥存储 + 加密保险库",
    "security.g1d":
      "密码、私钥、代理凭据与 API Key 仅存于 Windows Credential Manager、macOS Keychain 或 Linux Secret Service；无密钥环环境自动启用 Argon2id + AES-256-GCM 主密码保险库并支持空闲自动锁定。",
    "security.g2t": "TOFU 校验与密钥变更硬阻断",
    "security.g2d":
      "发送凭据前先展示服务端 SHA-256 指纹；若主机密钥发生异常变更则立即阻断认证，内置可视化 known_hosts 管理。",
    "security.g3t": "完整认证与交互式 2FA",
    "security.g3d":
      "支持多轮 keyboard-interactive（OTP / PAM）、Ed25519 / ECDSA / RSA 私钥、本机 SSH Agent、~/.ssh/config 导入与加密备份包。",
    "security.g4t": "签名校验自动更新",
    "security.g4d":
      "桌面端使用 Minisign 公钥验签，Android 端校验 SHA-256 与签名证书一致性，安全完成一键升级。",
    "download.title": "全平台下载",
    "download.sub": "官方云端高速直链下载（自动兜底 GitHub Releases），一次安装，后续可在客户端内一键签名更新。",
    "download.rec": "推荐 · 当前系统",
    "download.winTitle": "Windows 版",
    "download.winSub": "适用于 Windows 10 / 11 (x64)",
    "download.winExe": "下载 EXE 安装包",
    "download.winMsi": "MSI 企业安装包",
    "download.winNote": '推荐标准 NSIS 安装包（<span data-size="windows-nsis">约 6 MB</span>），支持应用内签名自动更新。',
    "download.macTitle": "macOS 版",
    "download.macSub": "适用于 macOS 13 及以上系统",
    "download.macArm": "Apple 芯片版 (M1–M4)",
    "download.macX64": "Intel 芯片版 (x64)",
    "download.macNote": '首次启动如遇 Gatekeeper 提示，<a href="#macos-guide">查看 3 步解锁教程 ↓</a>',
    "download.linuxTitle": "Linux 版",
    "download.linuxSub": "适用于 Ubuntu / Debian / 主流发行版",
    "download.linuxAppImage": "AppImage 通用版",
    "download.linuxDeb": "DEB 安装包",
    "download.linuxNote": "AppImage 赋权即可运行并支持应用内自动更新，亦可选标准 DEB 安装包。",
    "download.androidTitle": "Android 移动版",
    "download.mobileChip": "ARM64 手机 / 平板",
    "download.androidDesc":
      "适用于 Android 10+ · 独立触屏终端、粘滞 Ctrl/Esc 辅助键栏、SAF 文件传输、弱网断线保草稿与 SHA-256 应用内升级。",
    "download.androidBtn": "下载 Android APK",
    "guide.macPill": "macOS 首次启动指南",
    "guide.macTitle": "提示“已损坏 / 已被修改”或“无法验证开发者”？3 步解锁",
    "guide.macIntro":
      "TermPulse 为免费开源社区软件，暂未购买 Apple 付费公证证书。首次安装后执行一次隔离属性清除命令即可正常运行（并非安装包异常）。",
    "guide.macS1t": "拖入「应用程序」文件夹",
    "guide.macS1d": "打开 .dmg 后将 TermPulse.app 拖入 /Applications，切勿在磁盘映像窗口内直接运行。",
    "guide.macS2t": "在「终端」执行解锁命令",
    "guide.macS2d": "打开 Terminal，复制粘贴右侧命令并回车（无报错输出即表示成功）。",
    "guide.macS3t": "正常打开 TermPulse",
    "guide.macS3d": "从应用程序或启动台打开即可，仅首次安装需要执行一次。",
    "guide.macCmdLabel": "macOS 终端解锁命令",
    "guide.macTrouble": "执行后仍无法打开？查看排查命令",
    "guide.macT1": "提示 Permission denied：",
    "guide.macT2": "仍提示签名无效时本地临时重签：",
    "guide.linuxTitle": "Linux AppImage 与 DEB 运行方式",
    "guide.linuxDesc": "下载 AppImage 后赋权即可直接运行；Debian / Ubuntu 用户亦可使用 sudo dpkg -i *.deb 安装。",
    "guide.androidTitle": "Android APK 安装与签名更新",
    "guide.androidDesc":
      "下载 ARM64 APK 后点击安装即可；如系统提示来源限制，允许浏览器或文件管理器安装未知应用。内置应用内升级器会自动核对 SHA-256 校验值与签名证书一致性。",
    "guide.androidTip": "提示：所有主机配置均支持导出为加密备份包，换机迁移快速无忧。",
    "guide.checksumTitle": "安装包 SHA-256 校验值",
    "guide.thFile": "文件名",
    "guide.thSize": "大小",
    "guide.verifyTitle": "安装包完整性与签名校验",
    "guide.verifyDesc":
      "所有桌面端更新包均使用离线 Minisign 私钥签名（Ed25519 + BLAKE2b-512），你也可以在安装前独立核对 SHA-256 哈希或 Minisign 签名。",
    "guide.verifyPubkeyLabel": "官方 Minisign 公钥（ID: CA902DB7B4B54102）",
    "guide.verifyCmdLabel": "本地 SHA-256 / Minisign 校验示例",
    "faq.title": "常见问题",
    "faq.sub": "关于安全存储、macOS 解锁、自动更新与跨平台支持的常见解答。",
    "faq.q1": "TermPulse 如何保障服务器密码、私钥与 API Key 的安全？",
    "faq.a1":
      "所有敏感凭据均零明文落盘：优先保存在系统原生安全存储（Windows Credential Manager、macOS Keychain、Linux Secret Service）中；在无桌面密钥环环境下自动切换为主密码保护的 Argon2id + AES-256-GCM 加密保险库，并支持空闲自动锁定与内存清零。",
    "faq.q2": "智能补全或可选 AI 草稿会自动执行命令吗？",
    "faq.a2":
      "不会。TermPulse 坚持“补全与执行严格解耦”原则：无论 TUI 候选补全还是可选的 # 自然语言 AI 草稿，都只会填充到命令草稿中，并展示静态风险等级与解释，永远等待你手动检查并按回车执行。",
    "faq.q3": "侧边栏实时服务器监控会干扰终端或给服务器增加负担吗？",
    "faq.a3":
      "不会。监控复用当前已建立的 SSH 连接并通过独立的 exec 通道采集，完全不触碰你的交互式 PTY 会话；当侧边栏隐藏或应用切入后台时自动暂停轮询，单次采集严格限时 4 秒。",
    "faq.q4": "可以直接导入已有的 ~/.ssh/config 与跳板机配置吗？",
    "faq.a4":
      "支持。你可以一键导入本机 ~/.ssh/config（包含递归 Include 与 ProxyJump 跳板机关联），也支持导出/导入加密配置包，在多台电脑与 Android 设备间安全迁移主机清单。",
    "faq.q5": "应用内自动更新是如何验证完整性的？",
    "faq.a5":
      "桌面端内置 Minisign 公钥验签，更新包必须通过签名校验才能安装；Android 端流式下载 APK 后会核验 SHA-256 哈希与发布证书一致性，支持官方云端镜像与 GitHub Releases 双源兜底。",
    "oss.title": "免费开源",
    "oss.sub": "TermPulse 以 MIT 协议在 GitHub 完全开源。代码透明可审计，欢迎反馈建议与参与贡献。",
    "oss.repoDesc": "跨平台开源 SSH 终端、实时服务器监控与高速 SFTP 工作台",
    "oss.stars": "星标",
    "oss.forks": "复刻",
    "oss.starBtn": "在 GitHub 上加星标",
    "oss.releasesBtn": "全部历史版本",
    "oss.linksTitle": "社区与反馈",
    "oss.l1t": "GitHub Issues 问题反馈",
    "oss.l1d": "报告使用缺陷、提交功能建议或平台适配需求",
    "oss.l2t": "GitHub Releases 发布页",
    "oss.l2d": "获取各版本更新说明与备用安装包下载",
    "oss.l3t": "完整更新日志（Changelog）",
    "oss.l3d": "查看各个正式版本的新增特性与修复细节",
    "oss.l4t": "MIT 开源许可协议",
    "oss.l4d": "个人与商业环境均可自由免费使用与二次分发",
    "cta.title": "下载 TermPulse",
    "cta.sub": "免费开源，零明文凭据落盘。支持应用内签名自动更新，从此连接每一台服务器都顺手安心。",
    "cta.btnPrimary": "立即下载",
    "cta.btnSecondary": "选择其他平台与校验值",
    "cta.fine": "支持 Windows 10/11 (x64) · macOS 13+ (Apple Silicon / Intel) · Linux (AppImage / DEB) · Android 10+ (ARM64)",
    "footer.tagline": "开源跨平台 SSH 终端、实时服务器监控与高速 SFTP 工作台。",
    "footer.c1": "产品",
    "footer.c2": "平台",
    "footer.c3": "指南",
    "footer.c4": "开源",
    "footer.gMac": "macOS 首次启动",
    "footer.gLinux": "Linux 运行说明",
    "footer.gSha": "SHA-256 校验",
    "common.copy": "复制",
    "common.copied": "已复制",
    "common.copyFail": "复制失败",
    "palette.placeholder": "搜索下载包、功能演示、macOS 解锁或切换主题...",
  },
  en: {
    "meta.title": "TermPulse — Open-Source Cross-Platform SSH Terminal, Telemetry & SFTP Workbench",
    "nav.highlights": "Features",
    "nav.features": "Compare",
    "nav.security": "Security & AI",
    "nav.download": "Download",
    "nav.guide": "Guide",
    "nav.faq": "FAQ",
    "nav.search": "Quick Jump",
    "nav.downloadCta": "Download",
    "theme.system": "System",
    "theme.light": "Light",
    "theme.dark": "Dark",
    "hero.title": "Fast, modern, all-in-one<br />Cross-Platform SSH Workbench",
    "hero.badgeLeft": "Terminal, Telemetry & SFTP Unified",
    "hero.badgeRight": "Jump to any host, session, or snippet",
    "hero.lead":
      "A native desktop and mobile SSH workbench powered by Rust. Split panes, Agent-TUI completion, live server telemetry, and dual-channel SFTP — all inside one clean window.",
    "hero.ctaPrimary": "Download TermPulse",
    "hero.ctaVideo": "Watch 65s Full Film",
    "hero.ctaSecondary": "All Platforms & Checksums",
    "hero.metaDate": "Direct cloud mirror · Signed in-app auto-updates",
    "hero.metaReleases": "Release notes →",
    "hero.metaSpecs": "Windows 10/11 · macOS (Apple Silicon & Intel) · Linux · Android · Open Source MIT",
    "stage.playing": "Auto-preview running · click any tab to explore",
    "stage.paused": "Preview paused · click tabs to switch views",
    "stage.pause": "Pause",
    "stage.play": "Play",
    "stage.fullscreen": "Fullscreen",
    "stage.exitFs": "Exit Esc",
    "stage.chTerminal": "Split Terminal",
    "stage.chCompletion": "TUI & AI",
    "stage.chTelemetry": "GPU & Docker",
    "stage.chSftp": "SFTP & Editor",
    "stage.chForwards": "Forwards & Vault",
    "stage.chMobile": "Android App",
    "mock.hosts": "Workspaces",
    "mock.tmuxText": "Remote tmux session detected: deploy-watch (2 windows, detached)",
    "mock.tmuxBtn": "Safe Attach",
    "mock.backpressure": "# Ctrl+C < 1s response · 16ms output coalescing & backpressure",
    "mock.tuiComment": "# 4-source merged suggestions (Rule + Live SFTP Path + History + Snippet), strictly insert-only",
    "mock.tuiHead": "Agent-TUI · 44+ Built-in CLI Specs",
    "mock.tuiHint": "↑↓ Select · Tab Complete · → Ghost Text · Esc Dismiss",
    "mock.tagRule": "Rule",
    "mock.tagPath": "Path",
    "mock.tagHist": "Hist",
    "mock.tagSnip": "Snip",
    "mock.tuiD1": "Follow live service logs",
    "mock.tuiD2": "Live SFTP-Meta path",
    "mock.tuiD3": "2h ago · 14 runs",
    "mock.tuiD4": "Tab placeholder jump",
    "mock.cmdbarNote": "Command Bar: Enter inserts draft only — never auto-runs",
    "mock.telFoot": "Isolated SSH exec polling · Zero PTY interference · Linux / macOS / FreeBSD",
    "mock.telSvcTitle": "Docker Containers & Services",
    "mock.telSvcHint": "1-click safe fill",
    "mock.sftpSync": "Auto CWD Sync",
    "mock.sftpName": "Name",
    "mock.sftpSize": "Size",
    "mock.sftpPerm": "Perms",
    "mock.sftpXfer": "⬆ Uploading dist/assets (6-way · Resumable)",
    "mock.sftpSave": "Ctrl+S Atomic Save",
    "mock.fwdL": "-L Local Forward",
    "mock.fwdD": "-D Dynamic SOCKS5",
    "mock.fwdR": "-R Remote Forward",
    "mock.fwdActive": "● Active",
    "mock.fwdLDesc": "Internal PostgreSQL · 3 conns · 14.8 MB",
    "mock.fwdDDesc": "Intranet proxy · 12 conns · 82.4 MB",
    "mock.fwdRDesc": "Webhook tunnel · Auto-cleaned on exit",
    "mock.hopLocal": "💻 Local Client",
    "mock.mobileTitle": "Native Android ARM64 Companion Built for Touch",
    "mock.mobileDesc":
      "Full SSH terminal and SFTP workflows adapted for phones and tablets: edge-to-edge safe areas & IME keyboard handling, sticky Ctrl/Esc auxiliary bar, SAF transfers, weak-network draft preservation, and foreground keep-alive.",
    "stats.p1Label": "Platforms",
    "stats.p1Cap": "Windows · macOS · Linux · Android",
    "stats.p2Label": "Built-in CLI Specs",
    "stats.p2Cap": "Docker · K8s · systemd · DBs & more",
    "stats.p3Label": "Editor Grammars",
    "stats.p3Cap": "Lazy-loaded CodeMirror 6 modes",
    "stats.p4Label": "Plaintext Secrets",
    "stats.p4Cap": "OS Keyring + Argon2id Encrypted Vault",
    "video.title": "65-Second Complete Product Film: Cursor-Guided Walkthrough",
    "video.sub":
      "Captured directly from TermPulse's real desktop and mobile UI — split-pane SSH & tmux, live NVIDIA RTX GPU & Docker telemetry, 4-source Agent-TUI & guarded AI drafts, dual-channel SFTP & CodeMirror 6, -L/-R/-D port forwards & zero-plaintext keyring, and native Android ARM64.",
    "video.playLabel": "Play 65s Full Film (with Sound)",
    "video.playAria": "Play 65-second full product film",
    "video.ch1": "Split · tmux · Ctrl+K",
    "video.ch2": "GPU & Docker Monitor",
    "video.ch3": "Agent-TUI & AI Guard",
    "video.ch4": "SFTP & CodeMirror 6",
    "video.ch5": "Forwards & Keyring",
    "video.ch6": "Android ARM64 App",
    "video.specNote": "1280×720 · 30fps H.264 + AAC Soundtrack · Automatically switches between English and Chinese cuts",
    "video.directLink": "Download / Open MP4 directly →",
    "intro.lead": "An SSH workbench built for daily operations.",
    "intro.body":
      "Stop juggling separate terminals, SFTP clients, server monitors, and local editors. Split panes, smart completion, live metrics, and inline editing all share one multiplexed SSH connection.",
    "highlights.title": "Modern, fast, and effortless",
    "highlights.sub":
      "Rust-powered transport paired with on-demand WebGL rendering keeps Ctrl+C responsive even under heavy log floods.",
    "highlights.c1Title": "Live Server Pulse Without PTY Interference",
    "highlights.c1Desc":
      "Lightweight polling over an isolated SSH exec channel (4s timeout, auto-paused when hidden) streams smooth CPU, memory, and network sparklines right in the sidebar.",
    "highlights.c2Title": "5 Terminal Palettes & Instant Dark/Light Sync",
    "highlights.c2Desc":
      "Instant Dark/Light/System themes and live English/Chinese switching without dropping sessions. Pick a palette below to preview each terminal palette live.",
    "highlights.c3Title": "Keyboard-First Productivity",
    "highlights.c3Desc":
      "Recursive binary-tree splits up to 8 panes, geometric Alt+Arrow focus switching, global Command Palette, and safe broadcast input.",
    "highlights.k1": "Command Palette",
    "highlights.k2": "Pane Focus",
    "highlights.k3": "Atomic Save",
    "highlights.c4Title": "Four Isolated Channels Over One SSH Connection",
    "highlights.c4Desc":
      "Interactive PTY, SFTP metadata, 6-way concurrent transfers, and live telemetry multiplex cleanly over a single encrypted SSH transport.",
    "highlights.p1": "Encrypted SSH",
    "highlights.p2": "Interactive PTY",
    "highlights.p2s": "16ms Coalescing",
    "highlights.p3": "Dual SFTP",
    "highlights.p3s": "Meta + 6-way",
    "highlights.p4": "Telemetry Exec",
    "highlights.p4s": "Zero PTY Impact",
    "features.title": "Everything you need, in one window",
    "features.sub":
      "Workflows that usually require 3–4 separate apps come integrated out of the box in TermPulse.",
    "features.thNeed": "Daily Ops Task",
    "features.thOld": "Traditional Stack",
    "features.viewDemo": "View in preview ↑",
    "features.r1n": "Split Panes & Broadcast Input",
    "features.r1t": "Up to 8 panes, zoom, and safe Broadcast Input that skips full-screen vim/top panes automatically",
    "features.r1o": "Scattered windows or accidental keystrokes sent into vim",
    "features.r2n": "Smart Completion Without Mishaps",
    "features.r2t": "4-source TUI popup (Rules / Path / History / Snippets) + Ghost Text; silent on passwords, never auto-runs",
    "features.r2o": "Fragmented remote shell plugins per server",
    "features.r3n": "Live Load & Container Triage",
    "features.r3t": "CPU/Memory/Net sparklines, Docker containers & systemd services with one-click safe log commands",
    "features.r3o": "Repeatedly typing htop, df, docker ps, and journalctl",
    "features.r4n": "CWD-Synced SFTP & Inline Editing",
    "features.r4t": "Auto-follows terminal cd; 6-way transfers, pause/resume .part, and CodeMirror 6 atomic save",
    "features.r4o": "Opening a separate SFTP app and re-uploading local edits",
    "features.r5n": "Port Forwarding & Multi-Hop Bastions",
    "features.r5t": "Visual -L / -R / -D tunnels with live byte metrics, 5-hop ProxyJump, and SOCKS5/HTTP proxies",
    "features.r5o": "Memorizing long SSH flags with opaque tunnel errors",
    "features.r6n": "Production Guardrails & Recovery",
    "features.r6t": "Red PROD badges, multiline paste confirmation, backoff auto-reconnect, and 1-click tmux attach",
    "features.r6o": "Easy to mistake production tabs for staging servers",
    "features.r7n": "On-Call Mobile Access",
    "features.r7t": "Native Android ARM64 app with sticky aux keys, IME safe areas, draft protection, and keep-alive",
    "features.r7o": "Desktop-only tools or cramped mobile terminals",
    "sandbox.title": "Try Agent-TUI Completion",
    "sandbox.desc": "Pick a prefix below to see merged suggestions from rules, SFTP paths, history, and snippets.",
    "sandbox.foot": "Automatically silenced on password / passphrase / OTP prompts. Tab fills drafts only — never presses Enter.",
    "security.title": "Zero-Plaintext Security & Optional AI Drafts",
    "security.sub":
      "Credentials never touch disk in plaintext. Optional AI is off by default, supports local Ollama, and only drafts commands for manual review.",
    "security.aiTitle": "Natural-Language # Drafts Under Your Control",
    "security.aiDesc":
      "Works with OpenAI, DeepSeek, local Ollama, or any OpenAI-compatible API, showing an explanation and static risk level.",
    "security.aiWinTitle": "Command Bar · AI Draft Preview",
    "security.aiRiskTitle": "TermPulse · Static Risk Check",
    "security.aiNeverRun": "✓ Populates draft only — review before pressing Enter",
    "security.p1": "Find process on port 80",
    "security.p2": "Inspect exited container logs",
    "security.p3": "Top 10 largest files in /var/log",
    "security.guardTitle": "Secure by Default, Zero Plaintext",
    "security.g1t": "Native OS Keyring + Encrypted Fallback Vault",
    "security.g1d":
      "Passwords, private keys, proxy secrets, and API keys live in Windows Credential Manager, macOS Keychain, or Linux Secret Service — with an Argon2id + AES-256-GCM auto-locking vault fallback on headless systems.",
    "security.g2t": "TOFU Verification & Host-Key Hard Block",
    "security.g2d":
      "Verifies server SHA-256 fingerprints before sending credentials, blocks auth on key changes, and includes a built-in known_hosts manager.",
    "security.g3t": "Full Auth Including Interactive 2FA",
    "security.g3d":
      "Supports multi-round keyboard-interactive (OTP / PAM), Ed25519 / ECDSA / RSA keys, local SSH Agent, ~/.ssh/config import, and encrypted backup bundles.",
    "security.g4t": "Cryptographically Verified Updates",
    "security.g4d":
      "Desktop updates verify Minisign signatures; Android verifies SHA-256 checksums and signing certificate lineage before installing.",
    "download.title": "Download for All Platforms",
    "download.sub":
      "Direct high-speed cloud mirror with automatic GitHub Releases fallback and built-in signed updates.",
    "download.rec": "Recommended · Your OS",
    "download.winTitle": "Windows",
    "download.winSub": "Windows 10 / 11 (x64)",
    "download.winExe": "Download EXE Installer",
    "download.winMsi": "MSI Enterprise Installer",
    "download.winNote": 'Recommended NSIS installer (<span data-size="windows-nsis">~6 MB</span>) with signed in-app auto-updates.',
    "download.macTitle": "macOS",
    "download.macSub": "macOS 13 or later",
    "download.macArm": "Apple Silicon (M1–M4)",
    "download.macX64": "Intel (x64)",
    "download.macNote": 'First launch blocked by Gatekeeper? <a href="#macos-guide">3-step unlock guide ↓</a>',
    "download.linuxTitle": "Linux",
    "download.linuxSub": "Ubuntu / Debian / Major Distros",
    "download.linuxAppImage": "Universal AppImage",
    "download.linuxDeb": "DEB Package",
    "download.linuxNote": "Make AppImage executable to run with auto-updates, or install the standard DEB package.",
    "download.androidTitle": "Android Mobile",
    "download.mobileChip": "ARM64 Phone & Tablet",
    "download.androidDesc":
      "Android 10+ · Touch terminal, sticky Ctrl/Esc auxiliary keys, SAF file transfers, weak-network draft preservation, and verified APK updates.",
    "download.androidBtn": "Download Android APK",
    "guide.macPill": "macOS First-Launch Guide",
    "guide.macTitle": "Seeing \"App is damaged\" or \"Cannot be verified\"? Fix in 3 steps",
    "guide.macIntro":
      "Open-source community builds are not yet notarized with a paid Apple Developer certificate. Clearing the macOS quarantine attribute once allows normal launch.",
    "guide.macS1t": "Move to Applications",
    "guide.macS1d": "Open the .dmg and drag TermPulse.app into /Applications (do not launch directly inside the .dmg).",
    "guide.macS2t": "Clear quarantine in Terminal",
    "guide.macS2d": "Open Terminal, run the command on the right, and press Enter (no output means success).",
    "guide.macS3t": "Launch TermPulse",
    "guide.macS3d": "Open TermPulse normally from /Applications — only needed once after first install.",
    "guide.macCmdLabel": "macOS Terminal Unlock Command",
    "guide.macTrouble": "Still blocked? View troubleshooting commands",
    "guide.macT1": "If you see Permission denied:",
    "guide.macT2": "If signature still fails, ad-hoc re-sign once:",
    "guide.linuxTitle": "Linux AppImage & DEB Usage",
    "guide.linuxDesc": "Mark the AppImage executable to launch immediately, or install the .deb package with sudo dpkg -i *.deb.",
    "guide.androidTitle": "Android APK Install & Verified Updates",
    "guide.androidDesc":
      "Tap the downloaded ARM64 APK to install (allow installing from your browser/file manager if prompted). In-app updates verify SHA-256 hashes and certificate compatibility automatically.",
    "guide.androidTip": "Tip: Export an encrypted backup bundle anytime to migrate hosts cleanly across devices.",
    "guide.checksumTitle": "Release SHA-256 Checksums",
    "guide.thFile": "Filename",
    "guide.thSize": "Size",
    "guide.verifyTitle": "Verify Download Integrity & Signatures",
    "guide.verifyDesc":
      "Desktop updater artifacts are signed offline with Minisign (Ed25519 + BLAKE2b-512). You can independently verify SHA-256 hashes or .sig files before installing.",
    "guide.verifyPubkeyLabel": "Official Minisign Public Key (ID: CA902DB7B4B54102)",
    "guide.verifyCmdLabel": "Local SHA-256 / Minisign Verification Commands",
    "faq.title": "Frequently Asked Questions",
    "faq.sub": "Quick answers on security, macOS launch, auto-updates, and platform support.",
    "faq.q1": "How does TermPulse store passwords, private keys, and API keys?",
    "faq.a1":
      "Zero secrets are stored in plaintext. Credentials live in your OS native secure store (Windows Credential Manager, macOS Keychain, Linux Secret Service). On headless systems without a keyring, TermPulse uses an Argon2id + AES-256-GCM master-passphrase vault with configurable idle auto-lock.",
    "faq.q2": "Can smart completion or optional AI drafts execute commands automatically?",
    "faq.a2":
      "Never. Completion and execution are strictly decoupled. Both Agent-TUI completions and optional # AI drafts only fill the draft buffer with an explanation and static risk badge — you always review and press Enter manually.",
    "faq.q3": "Does live server telemetry interfere with my terminal session?",
    "faq.a3":
      "No. Telemetry runs over an isolated SSH exec channel with a strict 4-second timeout and automatically pauses whenever the sidebar is hidden or the app is backgrounded.",
    "faq.q4": "Can I import my existing ~/.ssh/config and jump hosts?",
    "faq.a4":
      "Yes. TermPulse imports ~/.ssh/config with recursive Include expansion and automatic ProxyJump linking, and also supports encrypted backup bundles for cross-device migration.",
    "faq.q5": "How are in-app updates verified?",
    "faq.a5":
      "Desktop updates verify a bundled Minisign public key signature before installation. Android streams APKs over allowlisted HTTPS endpoints and checks both SHA-256 hashes and signing certificate lineage.",
    "oss.title": "Free & Open Source",
    "oss.sub": "TermPulse is open-source under the MIT License on GitHub. Transparent, auditable, and community-driven.",
    "oss.repoDesc": "Open-source cross-platform SSH workbench with live telemetry and dual-channel SFTP",
    "oss.stars": "Stars",
    "oss.forks": "Forks",
    "oss.starBtn": "Star on GitHub",
    "oss.releasesBtn": "All Releases",
    "oss.linksTitle": "Community & Links",
    "oss.l1t": "GitHub Issues & Feedback",
    "oss.l1d": "Report bugs, request features, or share platform feedback",
    "oss.l2t": "GitHub Releases",
    "oss.l2d": "Browse release notes and mirror packages for every version",
    "oss.l3t": "Full Changelog",
    "oss.l3d": "Review feature highlights and fixes across releases",
    "oss.l4t": "MIT License",
    "oss.l4d": "Free for personal and commercial use",
    "cta.title": "Download TermPulse",
    "cta.sub": "Free, open-source, zero plaintext credentials, and signed in-app updates.",
    "cta.btnPrimary": "Download Now",
    "cta.btnSecondary": "All Platforms & Checksums",
    "cta.fine": "Windows 10/11 (x64) · macOS 13+ (Apple Silicon / Intel) · Linux (AppImage / DEB) · Android 10+ (ARM64)",
    "footer.tagline": "Open-source cross-platform SSH terminal, live telemetry & SFTP workbench.",
    "footer.c1": "Product",
    "footer.c2": "Platforms",
    "footer.c3": "Guides",
    "footer.c4": "Open Source",
    "footer.gMac": "macOS First Launch",
    "footer.gLinux": "Linux Setup",
    "footer.gSha": "SHA-256 Checksums",
    "common.copy": "Copy",
    "common.copied": "Copied",
    "common.copyFail": "Failed",
    "palette.placeholder": "Search downloads, preview tabs, macOS guide, or toggle theme...",
  },
};

const TUI_SAMPLES = {
  docker: {
    prompt: "$ docker ",
    ghost: "compose logs -f --tail=100",
    rows: {
      "zh-CN": [
        ["规则", "compose logs -f --tail=100", "实时查看服务日志"],
        ["路径", "compose -f ./docker-compose.prod.yml", "远端 SFTP 路径"],
        ["历史", "ps --format 'table {{.Names}}\\t{{.Status}}'", "高频历史"],
        ["收藏", "exec -it {{container}} sh", "Tab 占位跳转"],
      ],
      en: [
        ["Rule", "compose logs -f --tail=100", "Follow service logs"],
        ["Path", "compose -f ./docker-compose.prod.yml", "Live SFTP path"],
        ["Hist", "ps --format 'table {{.Names}}\\t{{.Status}}'", "Frequent history"],
        ["Snip", "exec -it {{container}} sh", "Tab placeholder"],
      ],
    },
  },
  kubectl: {
    prompt: "$ kubectl ",
    ghost: "get pods -n prod -o wide",
    rows: {
      "zh-CN": [
        ["规则", "get pods -n prod -o wide", "查看节点与 Pod 状态"],
        ["规则", "logs -f deploy/api-core --tail=200", "流式跟踪 Deployment"],
        ["历史", "rollout status deploy/api-core -n prod", "最近执行"],
        ["收藏", "top pods -n {{namespace}} --sort-by=memory", "内存排行片段"],
      ],
      en: [
        ["Rule", "get pods -n prod -o wide", "List pods with node info"],
        ["Rule", "logs -f deploy/api-core --tail=200", "Stream deployment logs"],
        ["Hist", "rollout status deploy/api-core -n prod", "Recent command"],
        ["Snip", "top pods -n {{namespace}} --sort-by=memory", "Memory sort snippet"],
      ],
    },
  },
  systemctl: {
    prompt: "$ systemctl ",
    ghost: "status caddy.service --no-pager",
    rows: {
      "zh-CN": [
        ["规则", "status caddy.service --no-pager", "检查服务运行状态"],
        ["规则", "reload nginx.service", "平滑重载配置"],
        ["历史", "list-units --type=service --state=failed", "排查异常服务"],
        ["收藏", "journalctl -u {{unit}} -n 100 -f", "关联日志模板"],
      ],
      en: [
        ["Rule", "status caddy.service --no-pager", "Inspect service state"],
        ["Rule", "reload nginx.service", "Graceful reload"],
        ["Hist", "list-units --type=service --state=failed", "Find failed units"],
        ["Snip", "journalctl -u {{unit}} -n 100 -f", "Follow unit journal"],
      ],
    },
  },
  path: {
    prompt: "$ ls -la /etc/nginx/",
    ghost: "conf.d/api.conf",
    rows: {
      "zh-CN": [
        ["路径", "conf.d/api.conf", "2.4 KB · 0644"],
        ["路径", "conf.d/default.conf → ../sites/api", "符号链接目标"],
        ["路径", "nginx.conf", "1.8 KB · 0644"],
        ["路径", "ssl/fullchain.pem", "证书目录"],
      ],
      en: [
        ["Path", "conf.d/api.conf", "2.4 KB · 0644"],
        ["Path", "conf.d/default.conf → ../sites/api", "Symlink target"],
        ["Path", "nginx.conf", "1.8 KB · 0644"],
        ["Path", "ssl/fullchain.pem", "TLS certs"],
      ],
    },
  },
};

const AI_PRESETS = {
  port: {
    "zh-CN": {
      prompt: "# 查找占用 80 端口的进程并显示对应命令行",
      risk: "低风险 · 只读查询",
      riskClass: "is-low",
      cmd: "ss -tlnp 'sport = :80' || lsof -nP -iTCP:80 -sTCP:LISTEN",
      explain: "仅查询当前监听 80 端口的 TCP 套接字与对应进程 PID，不修改任何系统状态。",
    },
    en: {
      prompt: "# Find which process is listening on port 80",
      risk: "Low Risk · Read-only",
      riskClass: "is-low",
      cmd: "ss -tlnp 'sport = :80' || lsof -nP -iTCP:80 -sTCP:LISTEN",
      explain: "Lists listening TCP sockets on port 80 and their owning process without modifying system state.",
    },
  },
  docker: {
    "zh-CN": {
      prompt: "# 查看最近异常退出的容器并输出最后 80 行日志",
      risk: "低风险 · 只读诊断",
      riskClass: "is-low",
      cmd: "docker ps -a --filter status=exited --format '{{.ID}} {{.Names}}' && docker logs --tail 80 <container_id>",
      explain: "先列出已退出容器的 ID 与名称，再按需检查末尾 80 行日志定位崩溃原因。",
    },
    en: {
      prompt: "# List exited containers and inspect the last 80 log lines",
      risk: "Low Risk · Diagnostic",
      riskClass: "is-low",
      cmd: "docker ps -a --filter status=exited --format '{{.ID}} {{.Names}}' && docker logs --tail 80 <container_id>",
      explain: "Lists exited containers first so you can inspect the trailing 80 lines of the failing container.",
    },
  },
  disk: {
    "zh-CN": {
      prompt: "# 找出 /var/log 目录下体积最大的前 10 个文件",
      risk: "中风险 · 大目录扫描",
      riskClass: "is-med",
      cmd: "du -ah /var/log 2>/dev/null | sort -rh | head -n 10",
      explain: "递归统计 /var/log 文件体积并降序取前 10；大日志目录可能产生一定磁盘读取 I/O。",
    },
    en: {
      prompt: "# Show the 10 largest files under /var/log",
      risk: "Medium Risk · Disk Scan",
      riskClass: "is-med",
      cmd: "du -ah /var/log 2>/dev/null | sort -rh | head -n 10",
      explain: "Computes sizes under /var/log and prints the top 10 entries; may generate brief disk read I/O.",
    },
  },
};

let currentLang = detectInitialLang();
let activeTuiSample = "docker";
let activeAiPreset = "port";
let lastReleaseData = null;

function detectInitialLang() {
  try {
    const saved = localStorage.getItem("tp-lang");
    if (saved === "zh-CN" || saved === "en") return saved;
  } catch {}
  const navLang = (navigator.language || "zh-CN").toLowerCase();
  return navLang.startsWith("zh") ? "zh-CN" : "en";
}

function t(key) {
  return I18N[currentLang]?.[key] ?? I18N["zh-CN"][key] ?? key;
}

function applyLanguage(lang) {
  currentLang = lang === "en" ? "en" : "zh-CN";
  document.documentElement.lang = currentLang;
  document.title = t("meta.title");
  try {
    localStorage.setItem("tp-lang", currentLang);
  } catch {}

  for (const el of document.querySelectorAll("[data-i18n]")) {
    const key = el.dataset.i18n;
    if (key) el.textContent = t(key);
  }
  for (const el of document.querySelectorAll("[data-i18n-html]")) {
    const key = el.dataset.i18nHtml;
    if (key) el.innerHTML = t(key);
  }

  const langLabel = document.getElementById("lang-btn-label");
  if (langLabel) langLabel.textContent = currentLang === "zh-CN" ? "简体中文" : "English";

  for (const item of document.querySelectorAll("[data-lang-opt]")) {
    item.setAttribute("aria-checked", String(item.dataset.langOpt === currentLang));
  }

  const paletteInput = document.getElementById("palette-input");
  if (paletteInput) paletteInput.placeholder = t("palette.placeholder");

  renderTuiSandbox(activeTuiSample);
  renderAiPreset(activeAiPreset);
  updateTourStatusText();
  syncPromoVideoLocale();
  if (lastReleaseData) applyReleaseData(lastReleaseData);
}

/* ==========================================================================
   Theme Switcher (System / Light / Dark + View Transitions Circular Wipe)
   ========================================================================== */
function getEffectiveTheme(mode) {
  if (mode === "dark") return "dark";
  if (mode === "light") return "light";
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

function syncThemeIcons(mode) {
  const map = {
    system: document.getElementById("theme-ico-system"),
    light: document.getElementById("theme-ico-light"),
    dark: document.getElementById("theme-ico-dark"),
  };
  for (const [k, el] of Object.entries(map)) {
    if (el) el.hidden = k !== mode;
  }
  for (const item of document.querySelectorAll("[data-theme-opt]")) {
    item.setAttribute("aria-checked", String(item.dataset.themeOpt === mode));
  }
}

function setThemeMode(mode, originEvent) {
  const effective = getEffectiveTheme(mode);
  const apply = () => {
    document.documentElement.dataset.themeMode = mode;
    document.documentElement.dataset.theme = effective;
    syncThemeIcons(mode);
    try {
      localStorage.setItem("tp-theme", mode);
    } catch {}
  };

  const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (!reduced && typeof document.startViewTransition === "function" && originEvent) {
    const x = originEvent.clientX ?? window.innerWidth - 120;
    const y = originEvent.clientY ?? 36;
    const endRadius = Math.hypot(
      Math.max(x, window.innerWidth - x),
      Math.max(y, window.innerHeight - y),
    );
    const transition = document.startViewTransition(apply);
    transition.ready
      .then(() => {
        document.documentElement.animate(
          {
            clipPath: [`circle(0px at ${x}px ${y}px)`, `circle(${endRadius}px at ${x}px ${y}px)`],
          },
          { duration: 420, easing: "cubic-bezier(0.2, 0.8, 0.2, 1)", pseudoElement: "::view-transition-new(root)" },
        );
      })
      .catch(() => {});
  } else {
    apply();
  }
}

function setupMenusAndTheme() {
  const initialMode = document.documentElement.dataset.themeMode || "system";
  syncThemeIcons(initialMode);

  window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
    if ((document.documentElement.dataset.themeMode || "system") === "system") {
      document.documentElement.dataset.theme = getEffectiveTheme("system");
    }
  });

  const dropdowns = [
    { btn: document.getElementById("theme-btn"), menu: document.getElementById("theme-menu") },
    { btn: document.getElementById("lang-btn"), menu: document.getElementById("lang-menu") },
  ];

  function closeAllDropdowns() {
    for (const d of dropdowns) {
      if (d.menu) d.menu.hidden = true;
      if (d.btn) d.btn.setAttribute("aria-expanded", "false");
    }
  }

  for (const d of dropdowns) {
    if (!d.btn || !d.menu) continue;
    d.btn.addEventListener("click", (e) => {
      e.stopPropagation();
      const willOpen = d.menu.hidden;
      closeAllDropdowns();
      d.menu.hidden = !willOpen;
      d.btn.setAttribute("aria-expanded", String(willOpen));
    });
  }

  for (const btn of document.querySelectorAll("[data-theme-opt]")) {
    btn.addEventListener("click", (e) => {
      setThemeMode(btn.dataset.themeOpt || "system", e);
      closeAllDropdowns();
    });
  }

  for (const btn of document.querySelectorAll("[data-lang-opt]")) {
    btn.addEventListener("click", () => {
      applyLanguage(btn.dataset.langOpt || "zh-CN");
      closeAllDropdowns();
    });
  }

  document.addEventListener("click", closeAllDropdowns);
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") closeAllDropdowns();
  });

  // Mobile drawer
  const mobileBtn = document.getElementById("mobile-menu-btn");
  const mobileDrawer = document.getElementById("mobile-drawer");
  if (mobileBtn && mobileDrawer) {
    mobileBtn.addEventListener("click", () => {
      const willOpen = mobileDrawer.hidden;
      mobileDrawer.hidden = !willOpen;
      mobileBtn.setAttribute("aria-expanded", String(willOpen));
    });
    for (const link of mobileDrawer.querySelectorAll("a")) {
      link.addEventListener("click", () => {
        mobileDrawer.hidden = true;
        mobileBtn.setAttribute("aria-expanded", "false");
      });
    }
  }
}

/* ==========================================================================
   Interactive Hero Stage (6 Real-UI Autoplaying Chapter Videos + Fullscreen)
   ========================================================================== */
let activeChapter = "terminal";
let activeHeroClipKey = null;
let tourPlaying = !window.matchMedia("(prefers-reduced-motion: reduce)").matches;
let tourManualPause = false;

function updateTourStatusText() {
  const dot = document.getElementById("tour-dot");
  const text = document.getElementById("tour-status-text");
  const toggleBtn = document.getElementById("tour-toggle-btn");
  if (dot) dot.classList.toggle("is-playing", tourPlaying);
  if (text) text.textContent = tourPlaying ? t("stage.playing") : t("stage.paused");
  if (toggleBtn) toggleBtn.textContent = tourPlaying ? t("stage.pause") : t("stage.play");
}

function syncHeroStageVideo(forceReload = false) {
  const video = document.getElementById("hero-stage-video");
  const source = document.getElementById("hero-stage-video-src");
  if (!video || !source) return;

  const loc = currentLang === "en" ? "en" : "zh";
  const clipUrl = `./media/clips/${loc}/${activeChapter}.mp4`;
  const posterUrl = `./media/promo-poster-${loc}.jpg`;
  const key = `${loc}:${activeChapter}`;

  video.loop = !tourPlaying;
  video.poster = posterUrl;

  if (forceReload || activeHeroClipKey !== key) {
    activeHeroClipKey = key;
    source.setAttribute("src", clipUrl);
    video.load();
  }

  if (!tourManualPause && !window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
    void video.play().catch(() => {});
  } else {
    video.pause();
  }
}

function setActiveChapter(chapter, opts = {}) {
  if (!CHAPTERS.includes(chapter)) return;
  activeChapter = chapter;
  for (const btn of document.querySelectorAll("[data-chapter]")) {
    btn.setAttribute("aria-selected", String(btn.dataset.chapter === chapter));
  }
  if (opts.playSingleLoop) {
    tourPlaying = false;
    tourManualPause = false;
    updateTourStatusText();
  }
  syncHeroStageVideo();
}

function pauseTour() {
  tourPlaying = false;
  tourManualPause = false;
  updateTourStatusText();
  syncHeroStageVideo();
}

function setupHeroStage() {
  const video = document.getElementById("hero-stage-video");

  if (video) {
    video.addEventListener("ended", () => {
      if (!tourPlaying || tourManualPause) return;
      const idx = CHAPTERS.indexOf(activeChapter);
      setActiveChapter(CHAPTERS[(idx + 1) % CHAPTERS.length]);
    });
  }

  for (const btn of document.querySelectorAll("[data-chapter]")) {
    btn.addEventListener("click", () => {
      setActiveChapter(btn.dataset.chapter, { playSingleLoop: true });
    });
  }

  const toggleBtn = document.getElementById("tour-toggle-btn");
  if (toggleBtn) {
    toggleBtn.addEventListener("click", () => {
      if (tourPlaying) {
        tourPlaying = false;
        tourManualPause = true;
      } else {
        tourPlaying = true;
        tourManualPause = false;
      }
      updateTourStatusText();
      syncHeroStageVideo();
    });
  }

  // "View in preview ↑" links in comparison table
  for (const jumpBtn of document.querySelectorAll("[data-jump-chapter]")) {
    jumpBtn.addEventListener("click", () => {
      const targetChapter = jumpBtn.dataset.jumpChapter;
      if (targetChapter) setActiveChapter(targetChapter, { playSingleLoop: true });
      document.getElementById("demo-stage-anchor")?.scrollIntoView({ behavior: "smooth", block: "center" });
    });
  }

  // Fullscreen preview overlay
  const stage = document.getElementById("hero-stage");
  const fsBtn = document.getElementById("fullscreen-btn");
  const fsClose = document.getElementById("fullscreen-close-btn");

  function setFullscreen(on) {
    if (!stage) return;
    stage.classList.toggle("is-fullscreen", on);
    document.body.style.overflow = on ? "hidden" : "";
  }

  if (fsBtn) fsBtn.addEventListener("click", () => setFullscreen(true));
  if (fsClose) fsClose.addEventListener("click", () => setFullscreen(false));
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && stage?.classList.contains("is-fullscreen")) {
      setFullscreen(false);
    }
  });

  updateTourStatusText();
  syncHeroStageVideo(true);
}

/* ==========================================================================
   Live Flowing Sparklines (CPU & Network) + Palette Swatches
   ========================================================================== */
function setupLiveSparklines() {
  const cpuSvg = document.getElementById("spark-cpu-svg");
  const netSvg = document.getElementById("spark-net-svg");
  const cpuReadout = document.getElementById("live-cpu-readout");
  const netReadout = document.getElementById("live-net-readout");
  const mockCpuVal = document.getElementById("mock-cpu-val");
  const mockCpuBar = document.getElementById("mock-cpu-bar");
  if (!cpuSvg || !netSvg) return;

  const count = 48;
  const cpuPts = Array.from({ length: count }, (_, i) => 26 + Math.sin(i * 0.42) * 10 + Math.cos(i * 0.17) * 6);
  const netPts = Array.from({ length: count }, (_, i) => 16 + Math.cos(i * 0.35) * 8 + Math.sin(i * 0.21) * 5);

  function renderSvg(svg, pts, strokeVar, gradId) {
    const w = 420;
    const h = 58;
    const step = w / (pts.length - 1);
    const coords = pts.map((v, i) => {
      const x = (i * step).toFixed(1);
      const y = (h - Math.max(4, Math.min(h - 4, (v / 70) * (h - 8)))).toFixed(1);
      return `${x} ${y}`;
    });
    const lineD = `M${coords.join(" L")}`;
    const areaD = `${lineD} L${w} ${h} L0 ${h} Z`;
    svg.innerHTML = `
      <defs>
        <linearGradient id="${gradId}" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stop-color="var(${strokeVar})" stop-opacity="0.28" />
          <stop offset="100%" stop-color="var(${strokeVar})" stop-opacity="0" />
        </linearGradient>
      </defs>
      <path d="${areaD}" fill="url(#${gradId})" />
      <path d="${lineD}" fill="none" stroke="var(${strokeVar})" stroke-width="2" stroke-linejoin="round" />
    `;
  }

  renderSvg(cpuSvg, cpuPts, "--series-cpu", "cpuGrad");
  renderSvg(netSvg, netPts, "--series-net", "netGrad");

  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;

  let phase = count;
  setInterval(() => {
    if (document.hidden) return;
    phase += 0.55;
    const nextCpu = Math.max(12, Math.min(58, 28 + Math.sin(phase * 0.65) * 11 + Math.cos(phase * 0.27) * 7 + (Math.random() - 0.5) * 4));
    const nextNet = Math.max(6, Math.min(48, 18 + Math.cos(phase * 0.5) * 9 + Math.sin(phase * 0.31) * 6 + (Math.random() - 0.5) * 3));
    cpuPts.shift();
    cpuPts.push(nextCpu);
    netPts.shift();
    netPts.push(nextNet);
    renderSvg(cpuSvg, cpuPts, "--series-cpu", "cpuGrad");
    renderSvg(netSvg, netPts, "--series-net", "netGrad");

    if (cpuReadout) cpuReadout.textContent = `${nextCpu.toFixed(1)}% · 8 vCPU · Linux`;
    if (netReadout) netReadout.textContent = `↓ ${(nextNet * 0.82).toFixed(1)} MB/s · ↑ ${(nextNet * 0.24).toFixed(1)} MB/s`;
    if (mockCpuVal) mockCpuVal.textContent = `${nextCpu.toFixed(1)}%`;
    if (mockCpuBar) mockCpuBar.style.width = `${Math.round(nextCpu)}%`;
  }, 850);
}

function setupPaletteSwatches() {
  const miniPreview = document.getElementById("mini-term-preview");
  const mockWindow = document.getElementById("mock-window");
  const miniLabel = document.getElementById("mini-palette-label");
  const mockLabel = document.getElementById("mock-palette-name");

  for (const btn of document.querySelectorAll("[data-palette-pick]")) {
    btn.addEventListener("click", () => {
      const palette = btn.dataset.palettePick || "slate";
      for (const sibling of document.querySelectorAll("[data-palette-pick]")) {
        sibling.setAttribute("aria-pressed", String(sibling === btn));
      }
      if (miniPreview) miniPreview.dataset.palette = palette;
      if (mockWindow) mockWindow.dataset.palette = palette;
      const label = PALETTE_LABELS[palette] || "Slate";
      if (miniLabel) miniLabel.textContent = label;
      if (mockLabel) mockLabel.textContent = label;
    });
  }
}

/* ==========================================================================
   Interactive Agent-TUI Sandbox & Optional AI Draft Presets
   ========================================================================== */
function renderTuiSandbox(key) {
  const sample = TUI_SAMPLES[key] || TUI_SAMPLES.docker;
  activeTuiSample = key;
  const promptEl = document.getElementById("sandbox-prompt");
  const listEl = document.getElementById("sandbox-list");
  if (promptEl) {
    promptEl.innerHTML = `${sample.prompt}<span class="t-muted">${sample.ghost}</span>`;
  }
  if (listEl) {
    const rows = sample.rows[currentLang] || sample.rows["zh-CN"];
    listEl.replaceChildren();
    for (const [tag, cmd, desc] of rows) {
      const row = document.createElement("div");
      row.className = "sandbox-row";
      const left = document.createElement("span");
      left.textContent = `[${tag}] ${cmd}`;
      const right = document.createElement("span");
      right.className = "t-muted";
      right.style.fontSize = "11px";
      right.textContent = desc;
      row.append(left, right);
      listEl.append(row);
    }
  }
  for (const btn of document.querySelectorAll("[data-tui-sample]")) {
    btn.setAttribute("aria-pressed", String(btn.dataset.tuiSample === key));
  }
}

function renderAiPreset(key) {
  const entry = (AI_PRESETS[key] || AI_PRESETS.port)[currentLang] || AI_PRESETS.port["zh-CN"];
  activeAiPreset = key;
  const promptEl = document.getElementById("ai-demo-prompt");
  const riskEl = document.getElementById("ai-demo-risk");
  const cmdEl = document.getElementById("ai-demo-cmd");
  const expEl = document.getElementById("ai-demo-explain");
  if (promptEl) promptEl.textContent = entry.prompt;
  if (riskEl) {
    riskEl.textContent = entry.risk;
    riskEl.className = `risk-badge ${entry.riskClass}`;
  }
  if (cmdEl) cmdEl.textContent = entry.cmd;
  if (expEl) expEl.textContent = entry.explain;
  for (const btn of document.querySelectorAll("[data-ai-preset]")) {
    btn.setAttribute("aria-pressed", String(btn.dataset.aiPreset === key));
  }
}

function setupInteractiveDemos() {
  for (const btn of document.querySelectorAll("[data-tui-sample]")) {
    btn.addEventListener("click", () => renderTuiSandbox(btn.dataset.tuiSample));
  }
  for (const btn of document.querySelectorAll("[data-ai-preset]")) {
    btn.addEventListener("click", () => renderAiPreset(btn.dataset.aiPreset));
  }
  renderTuiSandbox(activeTuiSample);
  renderAiPreset(activeAiPreset);
}

/* ==========================================================================
   Cursor Spotlight Glow, Scroll-Reveal & Active Nav Spy
   ========================================================================== */
function setupSpotlightAndScroll() {
  for (const card of document.querySelectorAll("[data-spotlight]")) {
    card.addEventListener("pointermove", (e) => {
      const rect = card.getBoundingClientRect();
      card.style.setProperty("--mx", `${e.clientX - rect.left}px`);
      card.style.setProperty("--my", `${e.clientY - rect.top}px`);
    });
  }

  const riseEls = Array.from(document.querySelectorAll("[data-rise]"));
  if ("IntersectionObserver" in window && riseEls.length > 0) {
    const io = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            entry.target.classList.add("is-visible");
            io.unobserve(entry.target);
          }
        }
      },
      { rootMargin: "0px 0px -60px 0px", threshold: 0.05 },
    );
    for (const el of riseEls) io.observe(el);
  } else {
    for (const el of riseEls) el.classList.add("is-visible");
  }

  const navLinks = Array.from(document.querySelectorAll(".mast-nav a[data-nav]"));
  const sections = navLinks.map((a) => document.getElementById(a.dataset.nav)).filter(Boolean);
  if (sections.length > 0) {
    const updateActiveNav = () => {
      const y = window.scrollY + 180;
      let currentId = null;
      for (const sec of sections) {
        if (sec.offsetTop <= y) currentId = sec.id;
      }
      for (const link of navLinks) {
        if (currentId && link.dataset.nav === currentId) {
          link.setAttribute("aria-current", "location");
        } else {
          link.removeAttribute("aria-current");
        }
      }
    };
    window.addEventListener("scroll", updateActiveNav, { passive: true });
    updateActiveNav();
  }
}

/* ==========================================================================
   Ctrl+K Quick-Jump Command Palette
   ========================================================================== */
function setupCommandPalette() {
  const dialog = document.getElementById("palette-dialog");
  const trigger = document.getElementById("palette-trigger");
  const input = document.getElementById("palette-input");
  const results = document.getElementById("palette-results");
  if (!dialog || !input || !results) return;

  function getCommands() {
    const isZh = currentLang === "zh-CN";
    return [
      { label: isZh ? "观看 65 秒全功能配乐宣传片（6 大模块）" : "Watch 65s Full Product Film (All 6 Modules)", cat: isZh ? "视频" : "Video", action: () => scrollToId("video-tour") },
      { label: isZh ? "下载 Windows / macOS / Linux / Android 安装包" : "Download for Windows / macOS / Linux / Android", cat: isZh ? "下载" : "Download", action: () => scrollToId("download") },
      { label: isZh ? "macOS 首次启动 3 步解锁（xattr -cr）" : "macOS First-Launch Unlock (xattr -cr)", cat: isZh ? "指南" : "Guide", action: () => scrollToId("macos-guide") },
      { label: isZh ? "查看演示：分屏终端与 tmux 恢复" : "Preview: Split Terminal & tmux", cat: isZh ? "演示" : "Preview", action: () => jumpDemo("terminal") },
      { label: isZh ? "查看演示：Agent-TUI 智能补全" : "Preview: Agent-TUI Completion", cat: isZh ? "演示" : "Preview", action: () => jumpDemo("completion") },
      { label: isZh ? "查看演示：实时服务器监控与 Docker" : "Preview: Live Server Telemetry", cat: isZh ? "演示" : "Preview", action: () => jumpDemo("telemetry") },
      { label: isZh ? "查看演示：双通道 SFTP 与 CodeMirror 6 编辑器" : "Preview: Dual-Channel SFTP & Editor", cat: isZh ? "演示" : "Preview", action: () => jumpDemo("sftp") },
      { label: isZh ? "查看演示：SSH 端口转发与 ProxyJump" : "Preview: Port Forwards & ProxyJump", cat: isZh ? "演示" : "Preview", action: () => jumpDemo("forwards") },
      { label: isZh ? "查看演示：Android ARM64 移动端" : "Preview: Android Mobile App", cat: isZh ? "演示" : "Preview", action: () => jumpDemo("mobile") },
      { label: isZh ? "零明文安全模型与可选 AI 草稿" : "Zero-Plaintext Security & Optional AI", cat: isZh ? "安全" : "Security", action: () => scrollToId("security") },
      { label: isZh ? "切换深色 / 浅色外观" : "Toggle Dark / Light Theme", cat: isZh ? "外观" : "Theme", action: () => {
        const next = document.documentElement.dataset.theme === "dark" ? "light" : "dark";
        setThemeMode(next);
      }},
      { label: isZh ? "Switch to English (切换英文)" : "切换为简体中文", cat: "Language", action: () => applyLanguage(isZh ? "en" : "zh-CN") },
      { label: "GitHub Repository (pppolf/TermPulse)", cat: "GitHub", action: () => window.open(`https://github.com/${GITHUB_REPO}`, "_blank", "noopener") },
    ];
  }

  function scrollToId(id) {
    document.getElementById(id)?.scrollIntoView({ behavior: "smooth" });
  }

  function jumpDemo(ch) {
    pauseTour();
    setActiveChapter(ch);
    scrollToId("demo-stage-anchor");
  }

  let activeIndex = 0;
  let filtered = [];

  function renderList(query) {
    const q = query.trim().toLowerCase();
    filtered = getCommands().filter((c) => !q || c.label.toLowerCase().includes(q) || c.cat.toLowerCase().includes(q));
    activeIndex = 0;
    results.replaceChildren();
    filtered.forEach((item, idx) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = `cmd-result-item${idx === 0 ? " is-active" : ""}`;
      btn.innerHTML = `<span>${item.label}</span><span class="cmd-result-cat">${item.cat}</span>`;
      btn.addEventListener("click", () => {
        dialog.close();
        item.action();
      });
      results.append(btn);
    });
  }

  function openPalette() {
    input.value = "";
    renderList("");
    dialog.showModal();
    input.focus();
  }

  trigger?.addEventListener("click", openPalette);

  document.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      if (dialog.open) dialog.close();
      else openPalette();
    }
  });

  input.addEventListener("input", () => renderList(input.value));
  input.addEventListener("keydown", (e) => {
    const items = Array.from(results.querySelectorAll(".cmd-result-item"));
    if (e.key === "ArrowDown" && items.length > 0) {
      e.preventDefault();
      activeIndex = (activeIndex + 1) % items.length;
      items.forEach((el, i) => el.classList.toggle("is-active", i === activeIndex));
    } else if (e.key === "ArrowUp" && items.length > 0) {
      e.preventDefault();
      activeIndex = (activeIndex - 1 + items.length) % items.length;
      items.forEach((el, i) => el.classList.toggle("is-active", i === activeIndex));
    } else if (e.key === "Enter" && filtered[activeIndex]) {
      e.preventDefault();
      dialog.close();
      filtered[activeIndex].action();
    }
  });

  dialog.addEventListener("click", (e) => {
    if (e.target === dialog) dialog.close();
  });
}

/* ==========================================================================
   Platform Detection, Live Manifest Loader & Copy Buttons
   ========================================================================== */
function detectPlatform() {
  const ua = (navigator.userAgent || "").toLowerCase();
  const plat = (navigator.platform || "").toLowerCase();
  if (ua.includes("android")) return "android";
  if (ua.includes("win") || plat.includes("win")) return "windows";
  if (ua.includes("mac") || plat.includes("mac")) return "macos";
  if (ua.includes("linux") || plat.includes("linux")) return "linux";
  return null;
}

function getPlatformPrimaryAssetKey(os) {
  switch (os) {
    case "windows":
      return "windows-nsis";
    case "macos":
      return "macos-arm64";
    case "linux":
      return "linux-appimage";
    case "android":
      return "android-arm64";
    default:
      return null;
  }
}

function getPlatformCtaLabel(os) {
  const zh = currentLang === "zh-CN";
  switch (os) {
    case "windows":
      return zh ? "下载 Windows 版" : "Download for Windows";
    case "macos":
      return zh ? "下载 macOS 版" : "Download for macOS";
    case "linux":
      return zh ? "下载 Linux 版" : "Download for Linux";
    case "android":
      return zh ? "下载 Android APK" : "Download Android APK";
    default:
      return zh ? "下载 TermPulse" : "Download TermPulse";
  }
}

function highlightCurrentPlatform() {
  const os = detectPlatform();
  if (!os) return;
  document.querySelector(`[data-platform="${os}"]`)?.classList.add("is-recommended");
  const badge = document.querySelector(`[data-rec="${os}"]`);
  if (badge) badge.hidden = false;

  if (os === "android") {
    const stack = document.getElementById("downloads-stack");
    const mobileWrap = document.getElementById("mobile-card-wrap");
    if (stack && mobileWrap) stack.prepend(mobileWrap);
  }
}

function formatBytes(bytes) {
  if (!Number.isFinite(bytes) || bytes <= 0) return "";
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function classifyAssetKey(filename) {
  const name = filename.toLowerCase();
  if (name.endsWith(".sig") || name.endsWith(".json") || name.endsWith(".tar.gz")) return null;
  if (name.endsWith("-setup.exe") || name.endsWith(".exe")) return "windows-nsis";
  if (name.endsWith(".msi")) return "windows-msi";
  if (name.endsWith(".dmg")) {
    return name.includes("aarch64") || name.includes("arm64") ? "macos-arm64" : "macos-x64";
  }
  if (name.endsWith(".appimage")) return "linux-appimage";
  if (name.endsWith(".deb")) return "linux-deb";
  if (name.endsWith(".apk")) return "android-arm64";
  return null;
}

function applyReleaseData(data) {
  lastReleaseData = data;
  const tag = data.tag || (data.version ? `v${String(data.version).replace(/^v/, "")}` : "v1.3.3");
  const pillVersion = document.getElementById("pill-version");
  if (pillVersion) pillVersion.textContent = tag;

  for (const el of document.querySelectorAll("[data-ver-tag]")) {
    el.textContent = tag;
  }

  const releaseMeta = document.getElementById("release-meta");
  if (releaseMeta && data.pub_date) {
    const parsed = new Date(data.pub_date);
    if (!Number.isNaN(parsed.getTime())) {
      const dateStr = parsed.toLocaleDateString(currentLang === "zh-CN" ? "zh-CN" : "en-US", {
        year: "numeric",
        month: "short",
        day: "numeric",
      });
      releaseMeta.textContent =
        currentLang === "zh-CN" ? `发布于 ${dateStr}` : `Released ${dateStr}`;
    }
  }

  const assetsMap = data.assets || {};
  const allButtons = Array.from(document.querySelectorAll("a[data-asset]"));
  const desktopButtons = allButtons.filter((b) => b.dataset.asset !== "android-arm64");
  let readyCount = 0;
  let desktopReadyCount = 0;

  for (const btn of allButtons) {
    const key = btn.dataset.asset;
    const item = key ? assetsMap[key] : null;
    const verEl = btn.querySelector("[data-ver-tag]");
    if (item && item.url) {
      btn.href = item.url;
      btn.removeAttribute("target");
      btn.removeAttribute("rel");
      btn.setAttribute("download", item.name || "");
      btn.removeAttribute("aria-disabled");
      const sizeText = formatBytes(item.size);
      if (verEl) verEl.textContent = sizeText || tag;
      if (sizeText) btn.title = `${item.name} (${tag} · ${sizeText})`;
      readyCount += 1;
      if (key !== "android-arm64") desktopReadyCount += 1;
    } else if (key === "android-arm64") {
      btn.href = `${GITHUB_ACTIONS_PAGE}/workflows/build-mobile.yml`;
      btn.target = "_blank";
      btn.rel = "noopener noreferrer";
      btn.removeAttribute("download");
      btn.removeAttribute("aria-disabled");
      if (verEl) verEl.textContent = "ARM64 ↗";
    } else {
      btn.href = `${GITHUB_RELEASES_PAGE}/latest`;
      btn.target = "_blank";
      btn.rel = "noopener noreferrer";
      btn.removeAttribute("download");
      btn.removeAttribute("aria-disabled");
      if (verEl) verEl.textContent = "Releases ↗";
    }
  }

  // Wire Hero & Bottom CTA smart OS primary buttons
  const os = detectPlatform();
  const primaryKey = getPlatformPrimaryAssetKey(os);
  const primaryAsset = primaryKey ? assetsMap[primaryKey] : null;
  const heroLabel = document.getElementById("hero-primary-label");
  const ctaLabel = document.getElementById("cta-primary-label");
  const osLabel = getPlatformCtaLabel(os);
  if (heroLabel) heroLabel.textContent = osLabel;
  if (ctaLabel) ctaLabel.textContent = osLabel;

  for (const id of ["hero-primary-dl", "cta-primary-dl"]) {
    const link = document.getElementById(id);
    if (!link) continue;
    if (primaryAsset && primaryAsset.url) {
      link.href = primaryAsset.url;
      link.setAttribute("download", primaryAsset.name || "");
    } else {
      link.href = "#download";
      link.removeAttribute("download");
    }
  }

  const winSizeEl = document.querySelector('[data-size="windows-nsis"]');
  if (winSizeEl && assetsMap["windows-nsis"]?.size) {
    winSizeEl.textContent = formatBytes(assetsMap["windows-nsis"].size);
  }

  // SHA-256 checksum table
  const entries = Object.values(assetsMap).filter((item) => item && item.name && item.sha256);
  const checksumBox = document.getElementById("checksum-box");
  const checksumVer = document.getElementById("checksum-ver");
  const tbody = document.getElementById("checksum-tbody");
  if (checksumBox && tbody && entries.length > 0) {
    if (checksumVer) checksumVer.textContent = tag;
    tbody.replaceChildren();
    for (const item of entries) {
      const tr = document.createElement("tr");
      const tdName = document.createElement("td");
      tdName.textContent = item.name;
      const tdSize = document.createElement("td");
      tdSize.textContent = formatBytes(item.size) || "—";
      const tdHash = document.createElement("td");
      tdHash.textContent = item.sha256;
      tr.append(tdName, tdSize, tdHash);
      tbody.append(tr);
    }
    checksumBox.hidden = false;
  }

  // Optional status banner when CI assets are syncing
  const banner = document.getElementById("status-banner");
  if (banner) {
    if (readyCount === 0) {
      banner.hidden = false;
      banner.innerHTML =
        currentLang === "zh-CN"
          ? `${tag} 安装包正在云端自动构建同步中，你也可以前往 <a href="${GITHUB_RELEASES_PAGE}" target="_blank" rel="noopener noreferrer">GitHub Releases ↗</a> 获取安装包。`
          : `${tag} installers are syncing to the mirror. You can also download directly from <a href="${GITHUB_RELEASES_PAGE}" target="_blank" rel="noopener noreferrer">GitHub Releases ↗</a>.`;
    } else if (desktopReadyCount < desktopButtons.length) {
      banner.hidden = false;
      banner.innerHTML =
        currentLang === "zh-CN"
          ? `${tag} 已有 ${readyCount} 个安装包就绪，其余平台正在同步 · <a href="${GITHUB_RELEASES_PAGE}" target="_blank" rel="noopener noreferrer">查看 Releases ↗</a>`
          : `${tag}: ${readyCount} packages ready; remaining platforms syncing · <a href="${GITHUB_RELEASES_PAGE}" target="_blank" rel="noopener noreferrer">GitHub Releases ↗</a>`;
    } else {
      banner.hidden = true;
    }
  }
}

async function loadReleaseManifest() {
  try {
    const res = await fetch(LOCAL_MANIFEST_URL, { cache: "no-store" });
    if (res.ok) {
      const data = await res.json();
      if (data && data.assets && Object.keys(data.assets).length > 0) {
        applyReleaseData(data);
        return;
      }
    }
  } catch {}

  try {
    const res = await fetch(GITHUB_LATEST_API, {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (res.ok) {
      const rel = await res.json();
      const assets = {};
      for (const a of rel.assets || []) {
        const key = classifyAssetKey(a.name || "");
        if (key && !assets[key]) {
          assets[key] = { name: a.name, size: a.size, url: a.browser_download_url };
        }
      }
      applyReleaseData({
        tag: rel.tag_name || "v1.3.3",
        version: (rel.tag_name || "1.3.3").replace(/^v/, ""),
        pub_date: rel.published_at,
        assets,
      });
      return;
    }
  } catch {}

  applyReleaseData({ tag: "v1.3.3", version: "1.3.3", assets: {} });
}

function applyGitHubStats(stats) {
  if (typeof stats?.stars === "number" && Number.isFinite(stats.stars)) {
    const s = stats.stars.toLocaleString();
    const navStar = document.getElementById("gh-star-count");
    const ossStar = document.getElementById("oss-stars");
    if (navStar) navStar.textContent = s;
    if (ossStar) ossStar.textContent = s;
  }
  if (typeof stats?.forks === "number" && Number.isFinite(stats.forks)) {
    const ossFork = document.getElementById("oss-forks");
    if (ossFork) ossFork.textContent = stats.forks.toLocaleString();
  }
}

function readGitHubStatsCache() {
  try {
    const raw = localStorage.getItem(GITHUB_STATS_CACHE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw);
    return parsed && typeof parsed === "object" ? parsed : null;
  } catch {
    return null;
  }
}

function writeGitHubStatsCache(payload) {
  try {
    localStorage.setItem(GITHUB_STATS_CACHE_KEY, JSON.stringify(payload));
  } catch {}
}

async function loadGitHubStats() {
  let mirrorUpdatedAt = 0;

  // 1. Primary: same-origin repo-stats.json synced by GitHub Actions (authenticated, CDN-backed, never 403-limited)
  try {
    const res = await fetch(LOCAL_REPO_STATS_URL, { cache: "no-store" });
    if (res.ok) {
      const data = await res.json();
      applyGitHubStats(data);
      const parsedTs = Date.parse(data?.updated_at || "");
      if (Number.isFinite(parsedTs)) {
        mirrorUpdatedAt = parsedTs;
      }
    }
  } catch {}

  const now = Date.now();
  const cached = readGitHubStatsCache();
  if (cached) {
    if (typeof cached.fetchedAt === "number" && now - cached.fetchedAt < GITHUB_STATS_TTL_MS) {
      if (cached.fetchedAt > mirrorUpdatedAt) {
        applyGitHubStats(cached);
      }
      return;
    }
    if (typeof cached.rateLimitedUntil === "number" && cached.rateLimitedUntil > now) {
      return;
    }
  }

  // If the same-origin snapshot was refreshed within the last 2 minutes, no need to spend visitor GitHub API quota
  if (mirrorUpdatedAt > 0 && now - mirrorUpdatedAt < 2 * 60 * 1000) {
    return;
  }

  // 2. Opportunistic live refresh from GitHub REST API (gracefully ignored if rate-limited or unreachable)
  try {
    const res = await fetch(GITHUB_REPO_API, {
      cache: "no-store",
      headers: { Accept: "application/vnd.github+json" },
    });
    if (res.status === 403 || res.status === 429) {
      const resetHeader = Number(res.headers.get("x-ratelimit-reset"));
      const resetMs = Number.isFinite(resetHeader) && resetHeader > 0
        ? Math.min(resetHeader * 1000, now + 60 * 60 * 1000)
        : now + GITHUB_RATE_LIMIT_COOLDOWN_MS;
      writeGitHubStatsCache({ rateLimitedUntil: Math.max(resetMs, now + 60 * 1000) });
      return;
    }
    if (!res.ok) return;
    const repo = await res.json();
    const live = {
      stars: typeof repo.stargazers_count === "number" ? repo.stargazers_count : null,
      forks: typeof repo.forks_count === "number" ? repo.forks_count : null,
      fetchedAt: Date.now(),
    };
    applyGitHubStats(live);
    writeGitHubStatsCache(live);
  } catch {}
}

function setupCopyButtons() {
  const timers = new WeakMap();

  function report(button, ok) {
    const tip = button.nextElementSibling;
    clearTimeout(timers.get(button));
    button.removeAttribute("data-copied");
    if (ok) button.setAttribute("data-copied", "");
    if (tip) tip.textContent = ok ? t("common.copied") : t("common.copyFail");
    timers.set(
      button,
      setTimeout(() => {
        button.removeAttribute("data-copied");
        if (tip) tip.textContent = "";
      }, 1800),
    );
  }

  async function copyTarget(button, targetId) {
    const el = document.getElementById(targetId);
    const text = el?.innerText.trim();
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      report(button, true);
    } catch {
      const ta = document.createElement("textarea");
      ta.value = text;
      ta.style.cssText = "position:fixed;opacity:0;top:0";
      document.body.append(ta);
      ta.select();
      try {
        report(button, document.execCommand("copy"));
      } catch {
        report(button, false);
      } finally {
        ta.remove();
      }
    }
  }

  for (const btn of document.querySelectorAll("[data-copy-target]")) {
    btn.addEventListener("click", () => {
      const targetId = btn.dataset.copyTarget;
      if (targetId) void copyTarget(btn, targetId);
    });
  }
}

/* ==========================================================================
   30-Second Promo Video Showcase (Locale Sync + Chapter Jump Controls)
   ========================================================================== */
let currentPromoLocale = null;

function syncPromoVideoLocale() {
  const video = document.getElementById("promo-video");
  const source = document.getElementById("promo-video-src");
  const playBtn = document.getElementById("promo-video-play");
  const directLink = document.getElementById("promo-video-direct");

  const targetLocale = currentLang === "en" ? "en" : "zh";
  const mp4Url = `./media/promo-${targetLocale}.mp4`;
  const posterUrl = `./media/promo-poster-${targetLocale}.jpg`;
  const chapterMap = PROMO_CHAPTER_TIMES[targetLocale] || PROMO_CHAPTER_TIMES.zh;

  // Keep Hero Stage chapter video matched to current locale
  syncHeroStageVideo();

  // Keep Full Film chapter seek timestamps matched to ZH/EN exact cuts
  for (const btn of document.querySelectorAll("[data-video-chapter]")) {
    const ch = btn.dataset.videoChapter;
    const info = ch && chapterMap[ch];
    if (!info) continue;
    btn.dataset.videoSeek = String(info.sec);
    const timeEl = btn.querySelector(".video-ch-time");
    if (timeEl) timeEl.textContent = info.label;
  }

  if (!video || !source) return;
  if (playBtn) playBtn.setAttribute("aria-label", t("video.playAria"));
  if (directLink) directLink.setAttribute("href", mp4Url);

  if (currentPromoLocale === targetLocale) return;

  const wasPlaying = !video.paused && !video.ended;
  const resumeTime = currentPromoLocale ? video.currentTime : 0;
  currentPromoLocale = targetLocale;

  video.poster = posterUrl;
  source.setAttribute("src", mp4Url);
  video.load();

  if (resumeTime > 0) {
    const restore = () => {
      try {
        video.currentTime = Math.min(resumeTime, video.duration || resumeTime);
      } catch {}
      if (wasPlaying) void video.play().catch(() => {});
    };
    video.addEventListener("loadedmetadata", restore, { once: true });
  }
}

function setupPromoVideo() {
  const shell = document.getElementById("promo-video-shell");
  const video = document.getElementById("promo-video");
  const playBtn = document.getElementById("promo-video-play");
  const chapterBtns = Array.from(document.querySelectorAll("[data-video-seek]"));
  if (!shell || !video) return;

  const setActiveChapterBtn = (activeBtn) => {
    for (const btn of chapterBtns) {
      btn.classList.toggle("is-active", btn === activeBtn);
    }
  };

  if (playBtn) {
    playBtn.addEventListener("click", () => {
      void video.play().catch(() => {});
    });
  }

  video.addEventListener("play", () => shell.classList.add("is-playing"));
  video.addEventListener("pause", () => shell.classList.remove("is-playing"));
  video.addEventListener("ended", () => shell.classList.remove("is-playing"));

  video.addEventListener("timeupdate", () => {
    if (!chapterBtns.length) return;
    const now = video.currentTime;
    let current = chapterBtns[0];
    for (const btn of chapterBtns) {
      if (now + 0.25 >= Number(btn.dataset.videoSeek || 0)) current = btn;
    }
    setActiveChapterBtn(current);
  });

  for (const btn of chapterBtns) {
    btn.addEventListener("click", () => {
      const sec = Number(btn.dataset.videoSeek || 0);
      setActiveChapterBtn(btn);
      const jumpAndPlay = () => {
        try {
          video.currentTime = sec;
        } catch {}
        void video.play().catch(() => {});
      };
      if (video.readyState >= 1) {
        jumpAndPlay();
      } else {
        video.addEventListener("loadedmetadata", jumpAndPlay, { once: true });
        video.load();
      }
    });
  }
}

/* ==========================================================================
   Bootstrap
   ========================================================================== */
setupMenusAndTheme();
setupPromoVideo();
applyLanguage(currentLang);
setupHeroStage();
setupLiveSparklines();
setupPaletteSwatches();
setupInteractiveDemos();
setupSpotlightAndScroll();
setupCommandPalette();
highlightCurrentPlatform();
setupCopyButtons();
void loadReleaseManifest();
void loadGitHubStats();
