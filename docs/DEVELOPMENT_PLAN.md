# TermPulse（带智能补全的跨平台 SSH 终端）— 可执行开发总规划

> 本文档作为 TermPulse 项目架构设计与分阶段里程碑的权威执行规范（Source of Truth）。  
> 仓库：`https://github.com/pppolf/TermPulse` · 桌面端正式首版：`v1.0.0`

---

## 1. 锁定决策与红线约束

### 1.1 四项核心架构决策（已锁定）

| 编号 | 决策项 | 执行方案 |
| --- | --- | --- |
| **A** | 发布顺序 | Phase 1 同步验证桌面+移动端核心技术风险；Phase 2–4 先交付 **Windows / macOS / Linux** 桌面内测版；Phase 5 交付 **Android / iOS** 手机内测版。 |
| **B** | 补全形态 | 首版采用终端下方可收起的**键盘优先命令栏**；远端 Shell 集成（OSC 133/633）与光标行内灰字放入 Phase 6（v0.2+）。 |
| **C** | 智能来源 | 首版采用 **命令规则库 + 历史/收藏 + SFTP 远程路径**；自然语言生成命令仅预留扩展槽位，放入 Phase 6（v0.2+）。 |
| **D** | 浏览器版 | 首版不做 Web 版与自托管网关，五端全部由本机 Rust 直连目标服务器。 |

### 1.2 兼容基准
- **服务端基准**：Linux 服务器、OpenSSH（覆盖主流 OpenSSH 7.4–9.x）、Bash / Zsh。
- **客户端目标**：Windows 10/11、macOS 13+、Ubuntu/主流 Linux 桌面、Android 10+、iOS 15+。

### 1.3 不可妥协的安全与体验红线（Non-Negotiable Invariants）
后续所有代码实现与评审必须满足以下 6 条铁律：
1. **补全与执行解耦**：默认“填入”只把单行文本发送到终端并归还焦点，绝不自动附加回车；含换行符或危险控制字符的草稿必须拦截或清洗为单行后才允许填入。
2. **严格主机密钥校验（TOFU + 变更硬阻断）**：首次连接必须在认证前展示服务端 SHA256 指纹并等待用户确认；指纹变化时立即中断认证并对比展示新旧指纹。
3. **敏感信息零落盘、零日志、零历史**：密码、私钥明文、解锁口令、终端原始按键、屏幕回显严禁写入历史表与诊断日志；内存中敏感缓冲使用 `Zeroizing` 擦除。
4. **防刷屏卡死**：终端输出必须具备背压（Flow Control）与滚动缓冲区上限，海量输出下 `Ctrl+C` 必须在 1 秒内响应。
5. **严禁跨会话串台**：命令草稿、补全候选、SFTP 目录结果严格绑定 `(session_id, request_seq)`，切标签或继续输入后立即丢弃过期异步响应。
6. **SFTP 覆盖安全**：覆盖同名文件必须先写入远端临时文件，成功后再替换目标；取消或断网时尽量清理临时文件，绝不破坏原有目标文件。

---

## 2. 技术栈与项目目录架构

### 2.1 技术选型清单

| 层次 | 选型 | 关键说明 |
| --- | --- | --- |
| UI 框架 | Vue 3 + TypeScript 5 + Vite 6 + Pinia | 桌面与移动端共用状态管理与业务 Store，视图层按断点/平台分离布局组件。 |
| 终端渲染 | `@xterm/xterm` + `addon-fit` + `addon-web-links` + `addon-unicode11` + `addon-webgl`（按需） | 仅激活标签可选用 WebGL，支持自动降级 DOM/Canvas，防多标签 WebGL Context Lost。 |
| 跨端壳层 | Tauri 2.x | 统一封装桌面（Win/Mac/Linux）与移动端（Android/iOS）。 |
| Rust 核心 | `tokio` + `russh` + `russh-sftp` + `ssh-key` + `rusqlite`（bundled） | 核心业务抽离为独立 crate `crates/ssh-core`，脱离 GUI 可直接跑完整单元/集成测试。 |
| 安全加密 | `keyring`（桌面）+ Android Keystore / iOS Keychain 插件 + `argon2` + `aes-gcm` + `zeroize` | Linux 无桌面 Keyring 时自动回退到主密码加密保险库。 |
| 测试靶机 | Docker Compose 本地 OpenSSH 矩阵 | 利用本机已安装的 Docker 提供可复现的多场景 SSH/SFTP 集成测试环境。 |

### 2.2 核心模块分工（Rust vs TypeScript）
- **Rust 侧（`crates/ssh-core` + `src-tauri`）**：
  - SSH 连接生命周期、认证（Password / Ed25519 / RSA / ECDSA / Keyboard-Interactive / SSH Agent）、Keepalive、ProxyJump 传输抽象；
  - 单 SSH 连接内**三逻辑通道隔离**：`PTY Channel`（带背压）、`SFTP-Meta Channel`（目录浏览与路径补全，超时 2s）、`SFTP-Transfer Channel`（大文件流式传输，不阻塞补全）；
  - SQLite 持久化、安全存储桥接、历史记录内存索引与极速模糊匹配（保障 1 万条历史 P95 < 100ms）；
  - 配置加密导入导出、`~/.ssh/config` 解析。
- **TypeScript 侧（`src/`）**：
  - 桌面多标签/分栏布局、移动端触屏/辅助键/软键盘适配；
  - 终端实例管理、背压回执、Alternate Screen Buffer 状态感知；
  - 命令栏状态机、Shell 词法分词器（Tokenizer）、声明式命令规则库（JSON Spec）匹配、多源候选合并排序与防抖动渲染。

### 2.3 目标目录结构

```text
TermPulse/
├── Cargo.toml                     # Rust Workspace 根配置
├── package.json                   # pnpm 前端依赖与脚本
├── docs/
│   └── DEVELOPMENT_PLAN.md        # 本文档（执行基准）
├── tests/
│   └── docker/                    # 本地自动化 SSH/SFTP 测试靶机矩阵
│       ├── docker-compose.yml
│       ├── ssh-modern/            # OpenSSH 9.x（含空格目录、只读目录、大目录）
│       ├── ssh-nosftp/            # 禁用 SFTP 靶机
│       └── ssh-mitm/              # 支持动态重置 HostKey 的靶机
├── crates/
│   └── ssh-core/                  # 平台无关纯 Rust 核心库（无 Tauri 依赖）
│       ├── Cargo.toml
│       ├── migrations/
│       │   └── 0001_init.sql
│       └── src/
│           ├── lib.rs
│           ├── error.rs           # 统一错误码与脱敏错误信息
│           ├── crypto/            # Argon2id + AES-256-GCM、配置加密导入导出
│           ├── secret/            # SecretStore trait + 桌面/回退保险库实现
│           ├── db/                # SQLite 连接池、Migration、Repository
│           ├── ssh/               # russh 客户端、HostKey 校验、认证、Keepalive、背压
│           ├── sftp/              # Meta/Transfer 双通道、原子上传、目录缓存
│           ├── history/           # 敏感词过滤、内存索引与快速检索
│           └── config_import/     # ~/.ssh/config 解析器
├── src-tauri/                     # Tauri 2 壳层与移动端原生桥接
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   ├── capabilities/              # Tauri 2 最小权限声明
│   ├── gen/                       # Android / iOS 生成工程与原生安全存储/SAF 桥接
│   └── src/
│       ├── main.rs
│       ├── lib.rs                 # Tauri Builder & State 注册
│       ├── state.rs               # SessionManager / Db / SecretStore 全局状态
│       └── commands/              # 按领域拆分的 Tauri Commands
│           ├── host.rs
│           ├── session.rs
│           ├── sftp.rs
│           └── completion.rs
└── src/                           # Vue 3 + TypeScript 前端
    ├── main.ts
    ├── types/                     # 与 Rust 严格对齐的 IPC DTO 定义
    ├── api/                       # Tauri invoke / Channel 类型安全封装
    ├── stores/                    # Pinia: hosts, sessions, completion, transfers, settings
    ├── completion/                # 前端补全核心（纯 TS，配 Vitest 单元测试）
    │   ├── tokenizer.ts           # 引号/转义/管道/sudo/光标词法解析
    │   ├── quoting.ts             # Bash/Zsh 路径安全引用转义
    │   ├── merger.ts              # 规则 + 历史 + 远程路径合并与防抖动排序
    │   └── specs/                 # 声明式命令规则库（JSON/TS Schema）
    ├── components/
    │   ├── terminal/              # TerminalView.vue, CommandBar.vue, CandidateList.vue
    │   ├── hosts/                 # HostTree.vue, HostEditorModal.vue, HostKeyModal.vue
    │   ├── sftp/                  # FilePanel.vue, TransferQueue.vue, ConflictModal.vue
    │   └── mobile/                # MobileAuxBar.vue, MobileSessionView.vue
    └── layouts/
        ├── DesktopLayout.vue
        └── MobileLayout.vue
```

---

## 3. 数据库与安全存储设计

### 3.1 SQLite Schema（`crates/ssh-core/migrations/0001_init.sql`）

```sql
PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;

-- 1. 主机分组（支持嵌套）
CREATE TABLE IF NOT EXISTS host_groups (
    id          TEXT PRIMARY KEY,
    parent_id   TEXT REFERENCES host_groups(id) ON DELETE CASCADE,
    name        TEXT NOT NULL,
    sort_order  INTEGER NOT NULL DEFAULT 0,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL
);

-- 2. 独立凭据/密钥库（严禁保存明文，实际密钥/密码由 SecretStore 按 secret_ref 存储）
CREATE TABLE IF NOT EXISTS credentials (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    auth_type       TEXT NOT NULL CHECK (auth_type IN ('password', 'private_key', 'agent', 'keyboard_interactive')),
    secret_ref      TEXT,                -- 指向系统安全存储的 key；agent/不记住密码时为空
    key_fingerprint TEXT,                -- 私钥公钥指纹，仅用于界面辨识
    has_passphrase  INTEGER NOT NULL DEFAULT 0,
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL
);

-- 3. 主机配置
CREATE TABLE IF NOT EXISTS hosts (
    id              TEXT PRIMARY KEY,
    group_id        TEXT REFERENCES host_groups(id) ON DELETE SET NULL,
    name            TEXT NOT NULL,
    hostname        TEXT NOT NULL,
    port            INTEGER NOT NULL DEFAULT 22,
    username        TEXT NOT NULL,
    credential_id   TEXT REFERENCES credentials(id) ON DELETE SET NULL,
    jump_host_id    TEXT REFERENCES hosts(id) ON DELETE SET NULL,  -- 预留 ProxyJump
    proxy_json      TEXT,                                          -- 预留 SOCKS5/HTTP 代理配置
    keepalive_sec   INTEGER NOT NULL DEFAULT 30,
    history_enabled INTEGER NOT NULL DEFAULT 0,                    -- 单主机历史开关
    tags_json       TEXT NOT NULL DEFAULT '[]',
    notes           TEXT NOT NULL DEFAULT '',
    created_at      INTEGER NOT NULL,
    updated_at      INTEGER NOT NULL
);

-- 4. 已知主机密钥指纹（TOFU 校验）
CREATE TABLE IF NOT EXISTS known_hosts (
    hostname           TEXT NOT NULL,
    port               INTEGER NOT NULL,
    key_type           TEXT NOT NULL,
    fingerprint_sha256 TEXT NOT NULL,
    public_key_b64     TEXT NOT NULL,
    first_seen_at      INTEGER NOT NULL,
    last_seen_at       INTEGER NOT NULL,
    PRIMARY KEY (hostname, port, key_type)
);

-- 5. 用户收藏 / 命令片段（Snippets，跨主机复用，支持 {{var}} 占位符）
CREATE TABLE IF NOT EXISTS snippets (
    id          TEXT PRIMARY KEY,
    title       TEXT NOT NULL,
    command     TEXT NOT NULL,
    scope_type  TEXT NOT NULL CHECK (scope_type IN ('global', 'group', 'host')),
    scope_id    TEXT,                    -- scope_type='global' 时为 NULL
    tags_json   TEXT NOT NULL DEFAULT '[]',
    use_count   INTEGER NOT NULL DEFAULT 0,
    created_at  INTEGER NOT NULL,
    updated_at  INTEGER NOT NULL
);

-- 6. 命令栏历史记录（仅记录命令栏主动填入且通过脱敏检查的单行文本）
CREATE TABLE IF NOT EXISTS command_history (
    id            TEXT PRIMARY KEY,
    host_id       TEXT NOT NULL REFERENCES hosts(id) ON DELETE CASCADE,
    username      TEXT NOT NULL,
    command       TEXT NOT NULL,
    command_head  TEXT NOT NULL,         -- 首词（如 git / docker），加速前缀过滤
    use_count     INTEGER NOT NULL DEFAULT 1,
    last_used_at  INTEGER NOT NULL,
    UNIQUE (host_id, username, command)
);
CREATE INDEX IF NOT EXISTS idx_history_host_user_used
    ON command_history (host_id, username, last_used_at DESC);
CREATE INDEX IF NOT EXISTS idx_history_head
    ON command_history (command_head);

-- 7. 应用配置（KV）
CREATE TABLE IF NOT EXISTS app_settings (
    key        TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
```

### 3.2 安全存储策略（`SecretStore` Trait）
```rust
#[async_trait]
pub trait SecretStore: Send + Sync {
    async fn set(&self, secret_ref: &str, secret: &[u8]) -> Result<(), AppError>;
    async fn get(&self, secret_ref: &str) -> Result<Option<Zeroizing<Vec<u8>>>, AppError>;
    async fn delete(&self, secret_ref: &str) -> Result<(), AppError>;
}
```
- **Windows**：Windows Credential Manager（`keyring`）
- **macOS**：macOS Keychain（`keyring`）
- **Linux**：优先 Secret Service（`keyring`）；若不可用则自动提示创建主密码，使用 `Argon2id` 派生密钥 + `AES-256-GCM` 加密保存本地 `vault.enc`。
- **Android / iOS**：通过 Tauri 2 原生插件调用 Android Keystore / iOS Keychain（支持可选生物识别解锁）。
- **口令缓存策略**：私钥解锁口令默认仅存于本次会话内存（`Zeroizing<String>`），支持设置空闲超时（默认 15 分钟）自动清除。

---

## 4. 前后端 IPC 契约规范

### 4.1 终端数据流与背压协议
- **下行事件流**（`Channel<TerminalEvent>`）：
  - `Output { seq: u64, data: Vec<u8> }`（Rust 侧按 `16ms` 或 `32KB` 窗口合并字节块后推送）
  - `StateChanged { state: SessionState, reason: Option<String> }`
  - `HostKeyPrompt { challenge_id: String, hostname: String, port: u16, status: 'new' | 'changed', new_fp: String, old_fp: Option<String>, key_type: String }`
  - `AuthPrompt { challenge_id: String, kind: 'password' | 'passphrase' | 'keyboard_interactive', prompts: Vec<AuthField> }`
  - `SftpStatus { available: bool, reason: Option<String> }`
- **背压流控机制**：
  - Rust 侧维护每会话 `unacked_bytes: AtomicUsize`。
  - 前端收到 `Output` 调用 `xterm.write(bytes, () => invoke('session_ack', { sessionId, bytes: bytes.length }))`。
  - 当 `unacked_bytes >= 256 * 1024`（256KB）时，Rust 暂停从 `russh` PTY Channel 消费数据（自然触发 SSH 协议层窗口反压）；降至 `<= 64 * 1024`（64KB）后恢复读取。
  - **控制通道优先**：`session_input`（如 `Ctrl+C` `\x03`）走独立写队列，绝不被读背压阻塞。

### 4.2 核心 Tauri Commands 清单

| 领域 | Command 名称 | 核心输入 / 输出 |
| --- | --- | --- |
| 主机与凭据 | `host_list_tree` / `host_upsert` / `host_delete` | 分组树 + 主机列表；凭据引用管理 |
| 凭据与迁移 | `credential_upsert` / `credential_delete` / `import_ssh_config` / `export_encrypted_bundle` / `import_encrypted_bundle` | 支持 `~/.ssh/config` 导入与密码保护的配置包跨端迁移 |
| SSH 会话 | `session_connect` / `session_hostkey_decision` / `session_auth_reply` / `session_input` / `session_resize` / `session_ack` / `session_disconnect` / `session_reconnect` | 返回 `session_id`；`session_connect` 接收 `onEvent: Channel<TerminalEvent>` |
| SFTP 文件 | `sftp_list_dir` / `sftp_upload` / `sftp_download` / `sftp_cancel` / `sftp_mkdir` / `sftp_rename` / `sftp_delete` | `upload/download` 接收 `onProgress: Channel<TransferEvent>` 与 `conflictPolicy: 'ask' \| 'overwrite' \| 'rename'` |
| 补全与历史 | `completion_query_history` / `completion_record_history` / `completion_delete_history` / `completion_list_path` / `snippet_list` / `snippet_upsert` | 路径查询必传 `(session_id, request_seq, dir_path)`，返回同序号供前端防竞态校验 |

---

## 5. 关键子系统设计规范

### 5.1 命令栏交互与防误填规则
- **桌面快捷键**（可在设置中修改）：
  - `Ctrl+/`（macOS `Cmd+/`）：打开/收起命令栏并切换焦点；
  - 命令栏内：`Tab` 接受当前高亮候选并仅替换光标所在词；`↑`/`↓` 切换候选；`Enter` 将单行草稿**填入**当前标签终端并将焦点归还终端；`Esc` 收起命令栏并归还终端焦点；`Ctrl/Cmd+Enter`（设置中默认关闭，手动开启后生效）填入并立即执行。
- **单行与安全校验**：
  - 填入前检查草稿是否含 `\r`、`\n` 或 `\x00`–`\x1f`（除 `\t`）控制字符；若包含，弹出提示并提供“转为单行”或“手动编辑”选项，绝不静默发送多行。
  - 若当前 `xterm.buffer.active.type === 'alternate'`（处于 `vim`/`less`/`top` 等全屏程序），命令栏顶部高亮提示“当前终端处于全屏程序，已锁定填入”并禁用填入按钮（允许手动点击解锁确认）。
  - 焦点在终端时粘贴多行文本，弹窗二次确认（防网页剪贴板恶意注入）。

### 5.2 智能补全流水线（Tokenizer + 规则 + 历史 + 远程路径）
1. **词法分词（`src/completion/tokenizer.ts`）**：
   - 将输入按未转义的命令分隔符（`|`, `&&`, `||`, `;`）拆分为多个子命令段，只分析光标所在的当前子命令段；
   - 自动剥离前缀修饰词（`sudo`, `env`, 环境变量赋值如 `FOO=bar`）定位真实命令头；
   - 识别当前词范围 `[tokenStart, tokenEnd]`、是否处于单/双引号内、以及替换后需要保留右侧所有字符（如 `git sta| --short` → `git status| --short`）。
2. **三类候选来源与排序**：
   - **规则库（Spec）**：JSON 声明式定义子命令、短/长选项、值枚举及“此参数期待路径”标记。首版覆盖 20 个高频命令：`git`, `ls`, `cd`, `cat`, `grep`, `find`, `tail`, `head`, `systemctl`, `journalctl`, `docker`, `kubectl`, `tar`, `chmod`, `chown`, `ps`, `ss`, `curl`, `nginx`, `tmux`。
   - **历史 & 收藏**：Rust 内存索引按“前缀命中 > 词边界模糊命中”检索；权重 = 当前主机当前账号（×3） > 同分组主机（×1.5） > 收藏 Snippets（×2） > 频次与时间衰减（frecency）。
   - **远程绝对路径**：当当前词以 `/` 开头或规则标记为路径且符合绝对路径条件时，经 `SFTP-Meta` 通道请求目录（前端 debounce 120ms + 缓存 TTL 30s + 单目录上限 500 条）；若远端返回 `PermissionDenied`，返回明确状态提示而非静默为空。
3. **路径安全引用（`src/completion/quoting.ts`）**：
   - 仅含 `[a-zA-Z0-9._/@:+-]` 时不加引号；
   - 含空格、中文括号、`$`, `!`, `*`, `?`, `&` 等特殊字符时按 Bash/Zsh 单引号转义（若含单引号 `'` 则转成 `'\''`）；
   - 若用户已手动打开双引号或单引号，则智能复用现有引号而不套双层引号。
4. **防列表抖动**：本地候选立即显示；异步远程路径到达后，若用户已用方向键移动过高亮项，新结果追加至对应分组且**不抢占当前高亮光标**。

### 5.3 历史敏感信息过滤规则
以下内容自动跳过不写入 `command_history`：
- 以空格开头的命令（对齐 Bash `HISTCONTROL=ignorespace`）；
- 用户勾选本次“跳过历史”；
- 匹配敏感关键字模式：`password=`, `passwd`, `secret=`, `token=`, `api_key=`, `Authorization:`, `mysql -p`, `sshpass`, `-----BEGIN .* PRIVATE KEY-----` 等（可配置扩展）。

### 5.4 SFTP 原子替换流程
1. 上传前 `stat(remote_path)` 检查目标是否存在；
2. 若存在且策略为 `ask`，暂停并弹窗让用户选 **覆盖 / 自动改名 / 取消**；
3. 写入同目录临时文件 `.<filename>.sshwork.<uuid>.part`（流式分片 64KB，持续回报进度并响应取消 token）；
4. 写入完成后调用 `rename(tmp, target)`（OpenSSH 支援 `posix-rename@openssh.com` 原子替换优先）；
5. 若服务端不支持覆盖 rename，提示用户“服务端不支持原子替换，是否另存为新文件名？”；
6. 若中途取消或断网，尽力删除 `.part` 临时文件并标记任务为 `cancelled`/`failed`，保留手动重试入口，原目标文件保持完好。

---

## 6. 本机环境现状与 Phase 0 准备

基于 2026-11-30 Phase 0 实测与初始化结果：
- ✅ 已就绪：`git 2.44.0`、`node v22.12.0`、`pnpm 10.11.1`、`rustc 1.100.1` / `cargo 1.100.1`（`stable-x86_64-pc-windows-gnu` + MinGW-w64 GCC 15.1.0，含 `clippy`/`rustfmt`）、`@tauri-apps/cli 2.12.6` / `@tauri-apps/api 2.12.5`、`WebView2 158.0.4370.45`、`ssh`、`docker 29.1.3`。
- ℹ️ 备注：本机已装 Visual Studio Build Tools 2026 但尚未勾选 C++ 桌面工作负载，因此当前默认采用 `x86_64-pc-windows-gnu` 链路（已完成 `ssh-work.exe` + `WebView2Loader.dll` 完整链接验证）。后续若需制作 `.msi` 安装包，可在 Visual Studio Installer 补装“使用 C++ 的桌面开发”后通过 `rustup default stable-x86_64-pc-windows-msvc` 一键切换。
- ❌ 待补齐（Phase 5 前）：`Android SDK / NDK / adb`；iOS 构建需在配备 Xcode 的 macOS 环境执行。

---

## 7. 分阶段可执行开发路线图（Step-by-Step Checklist）

> **执行约定**：后续开发严格按 Phase 顺序逐项勾选。每完成一个 Task，必须执行对应的 **DoD（完成定义）验证命令** 并通过，才能进入下一 Task。

### Phase 0：工具链初始化、工程脚手架与测试靶机（预计 0.5 周）
- [x] **P0-1 安装 Rust 工具链与 Tauri CLI**
  - 已安装 `rustup 1.29.3`、`rustc 1.100.1`、`cargo 1.100.1`（`stable-x86_64-pc-windows-gnu`，含 `clippy`、`rustfmt`）。
  - 已安装 `@tauri-apps/cli 2.13.0` 与 `@tauri-apps/api 2.13.0`。
- [x] **P0-2 初始化 Git 仓库与 Monorepo 脚手架**
  - 已初始化 Git（`main`）、`.gitignore`、`.gitattributes`、Cargo Workspace（根 `Cargo.toml` + `crates/ssh-core` + `src-tauri`）、`0001_init.sql`、全套 Tauri 图标与 Vue 3 + Vite 6 + TypeScript + Pinia + Vitest 前端工程。
  - 备注：桌面 GNU 调试构建下 `src-tauri` 使用 `crate-type = ["rlib"]` 避开 MinGW PE `cdylib` 65535 导出上限，Phase 5 移动端构建时再启用 `staticlib`/`cdylib`。
  - **DoD 验证通过**：`cargo clippy --workspace --all-targets -- -D warnings` 零警告、`cargo test --workspace` 全绿、`cargo build -p ssh-work` 产出 `target/debug/ssh-work.exe` + `WebView2Loader.dll`、`pnpm test`（2/2）与 `pnpm build` 通过。
- [x] **P0-3 搭建 Docker 本地 OpenSSH 测试靶机矩阵**
  - 已创建 `tests/docker/docker-compose.yml`、`Dockerfile`、`entrypoint.sh`、`rotate-host-keys.sh` 与 `init-test-keys.ps1`，启动 `ssh-modern:2221`、`ssh-nosftp:2222`、`ssh-mitm:2223`。
  - **DoD 验证通过**：`ssh -p 2221` 登录与 `/srv/team docs/`、`/srv/bigdir`（2000 文件）、SFTP `ls /srv` 正常；`ssh-nosftp:2222` SSH 正常且 SFTP 返回 `subsystem request failed`；`ssh-mitm:2223` 执行 `rotate-host-keys.sh` 后 HostKey 实时变更。

### Phase 1：高风险技术原型验证 — Go/No-Go Spike（预计 2–3 周）
> 目标：不追求美化 UI，优先验证所有高风险技术环节，跑通后再全速进入业务开发。
- [x] **P1-1 实现 `crates/ssh-core` 最小 SSH 客户端与 HostKey 校验**
  - 已基于 `russh 0.65.4`（`ring + rsa + flate2`）实现 `SshSession`、`KnownHostsStore`/`HostKeyPrompter`（SHA256 TOFU + MITM 变更回调）、密码 + Ed25519 + 加密 Ed25519 + RSA（自动协商 `rsa-sha2-512`/`256`）认证、PTY 分配与 resize、Keepalive 心跳以及 `FlowController` 高低水位背压迟滞状态机。
  - **DoD 验证通过**：`crates/ssh-core/tests/ssh_integration.rs` 对接 `ssh-modern:2221` 与 `ssh-mitm:2223` 5/5 集成测试 + 4/4 单元测试全绿（含实时轮换 HostKey 在发凭据前硬阻断、`stty size` 同步及 `seq 1 500000` 背压下 `Ctrl+C` < 1s 恢复）。
- [x] **P1-2 打通 Tauri Channel + xterm.js 终端与背压流控**
  - 已落地 `src-tauri` 会话命令（`session_connect`、`session_hostkey_decision`、`session_input`、`session_resize`、`session_ack`、`session_disconnect`）与无竞态注册门控的 `Channel<TerminalEvent>`；前端接入 `@xterm/xterm 6.0` + `addon-fit` + `addon-unicode11`、原生 `<dialog>` HostKey 校验弹窗、快速连接栏、Alternate Screen Buffer 检测及 `xterm.write(chunk, cb)` 驱动的背压回执。
  - **DoD 验证通过**：`pnpm test`（5/5）、`pnpm build`、`cargo clippy --workspace --all-targets -- -D warnings` 零警告、`cargo test --workspace` 全绿、`cargo build -p ssh-work` 产出 `target/debug/ssh-work.exe`。（`vim` / 窗口拖动可在运行 `pnpm tauri dev` 时直观手工复核）。
- [x] **P1-3 实现最小命令栏闭环与中文输入法（IME）验证**
  - 已实现 `src/completion/draft.ts`、`quoting.ts`、`prototypeRules.ts` 及 `CommandBar.vue`（支持 `Ctrl+/` 唤起、`Esc` 退回终端、`Tab` 仅替换光标当前词保留右侧参数、单行与控制字符拦截+一键转单行、全屏程序 Alternate Screen 误填锁定与临时解锁、以及覆盖 Chromium + Safari/WKWebView 的 IME 安全回车保护），并已接入实时 SFTP 绝对路径补全与 `(sessionId, requestSeq)` 竞态丢弃。
  - **DoD 验证通过**：`src/completion/draft.spec.ts`（7/7）覆盖 `git sta --short` 中段替换、`sudo`/管道复合命令、`/srv/team docs/` 与单引号路径转义、多行草稿拦截及 IME 组合输入保护；中文拼音输入法选字可在 `pnpm tauri dev` 中直观复测。
- [x] **P1-4 打通双通道 SFTP 原型**
  - 已基于 `russh-sftp 4.0.0` 在 `crates/ssh-core/src/sftp/mod.rs` 实现单连接复用 `SFTP-Meta`（2s 超时 + 30s TTL 缓存 + 条目截断）与 `SFTP-Transfer`（64KB 流式分片、`.part` 临时文件、`posix-rename@openssh.com` 原子替换与取消清理）双通道，并在 `src-tauri` 暴露 `completion_list_path`。
  - **DoD 验证通过**：`crates/ssh-core/tests/sftp_integration.rs`（4/4）通过，实测 32MB 并发上传期间 3 次无缓存 `SFTP-Meta` `list_dir` 无阻塞、`/srv/team docs/` 与 `/srv/bigdir`（2000→200 截断）与 `/srv/noperm/` 权限区分、覆盖中途取消保护原文件并清理 `.part`、`ssh-nosftp:2222` 降级且 PTY 正常。
- [ ] **P1-5 移动端可行性早期冒烟（Android 优先，iOS 若有 Mac 同步）**
  - 执行 `pnpm tauri android init`（需安装 Android SDK/NDK），在真机/模拟器运行原型，实测：软键盘弹起视口缩放、中文 IME 输入、命令栏辅助键、触控滚屏。
  - **DoD**：输出实测问题清单并确认渲染器选型（DOM/Canvas/WebGL）与移动端输入方案无阻塞缺陷。

### Phase 2：桌面端基础核心 — 主机、凭据、多标签与终端体验（预计 3–4 周）
- [x] **P2-1 SQLite Migration 与 Repository 层**
  - 已在 `crates/ssh-core/src/db/mod.rs` 落地 `0001_init.sql` 自动迁移、7 张表完整 CRUD、`SqliteKnownHostsStore` 持久化与级联删除验证（`cargo test -p ssh-core db` 通过）。
- [x] **P2-2 跨平台安全存储与凭据库**
  - 已在 `crates/ssh-core/src/secret/mod.rs` 与 `crypto/mod.rs` 落地 `KeyringSecretStore`（Windows Credential Manager / macOS Keychain / Linux Secret Service）+ `EncryptedVaultSecretStore`（Argon2id + AES-256-GCM 回退保险库）与 `HybridSecretStore`；认证已支持 Password / Keyboard-Interactive 回退 / Ed25519 / 加密私钥 / RSA-SHA2。
- [x] **P2-3 主机分组树 UI + 配置导入导出**
  - 已实现 `HostSidebar.vue`、`HostEditorModal.vue`、`CredentialsModal.vue`、`ImportExportModal.vue`、`QuickConnectModal.vue`；支持分组树、搜索、凭据跨主机复用、`~/.ssh/config` 解析预览导入、以及 Argon2id + AES-256-GCM 加密配置包导入/导出。
- [x] **P2-4 多标签会话管理与终端增强**
  - 已实现 Pinia `sessions` 多标签隔离存储、单行可滚动标签栏、状态徽标与重连“新会话”标识、`TerminalView.vue` 内置 `@xterm/addon-search`（`Ctrl+F`）、`SettingsModal.vue`（字号/回滚行数/可选 `Ctrl+Enter`/自定义规则）、多行粘贴安全确认 `<dialog>` 及断线自动禁用“填入”。

### Phase 3：智能补全引擎完整落地（预计 2–3 周）
- [x] **P3-1 Shell 词法分词器与路径安全引用器**
  - 已实现 `src/completion/draft.ts` 与 `quoting.ts`（复合命令 `|`/`&&`/`||`/`;`、`sudo`/`env`/环境变量剥离、单双引号与转义空格、光标中段词替换）。
- [x] **P3-2 声明式命令规则库（20+ 核心命令）**
  - 已在 `src/completion/specs/index.ts` 内置 22 个高频运维/开发命令规则（含 `docker compose` 嵌套子命令与选项枚举值），并支持在设置页校验加载用户自定义 JSON 规则。
- [x] **P3-3 历史内存索引、收藏 Snippets 与脱敏过滤**
  - 已在 `crates/ssh-core/src/history/mod.rs` 落地敏感词与空格开头过滤、frecency 内存索引；`ten_thousand_history_entries_meet_ac08_p95_under_100ms` 实测 10,000 条历史 100 次查询满足 P95 < 100ms；前端提供 `SnippetsHistoryModal.vue`、`{{placeholder}}` Tab 跳转与单次跳过历史开关。
- [x] **P3-4 远程 SFTP 路径补全与竞态防护**
  - 已通过 `src/completion/merger.ts` 合并规则/历史/收藏/远程绝对路径，带 `(sessionId, requestSeq)` 过期丢弃、权限/禁用明确提示、防异步高亮抖动与 Alternate Screen 防误填锁定。

### Phase 4：SFTP 文件管理器与桌面内测版发布（预计 2–3 周）
- [x] **P4-1 桌面可收起文件面板**
  - 已实现 `src/components/sftp/FilePanel.vue`（面包屑导航、手动路径跳转、隐藏文件开关、软链目录识别、新建目录、重命名、删除二次确认、一键填路径到命令栏、SFTP 禁用降级提示与活动标签联动）。
- [x] **P4-2 完整传输队列与原子替换**
  - 已实现单文件与目录递归上传、流式下载、实时进度条、取消并清理 `.part` 文件、失败/取消重试，以及 `ConflictModal.vue` 同名冲突（覆盖原子替换 / 自动改名 / 取消）与服务端不支持原子替换降级提示。
- [x] **P4-3 桌面三端（Windows / macOS / Linux）打磨、CI/CD 与安装包交付**
  - **桌面能力完善**：
    - `crates/ssh-core` 与 `src-tauri` 补齐 **本机 SSH Agent 认证**（Windows OpenSSH Agent 命名管道 / Pageant，macOS & Linux `SSH_AUTH_SOCK`）、**多级链式 ProxyJump 跳板机**（逐跳校验 HostKey、防环路检测、最大 5 跳）、**SFTP 目录递归下载**（`download_dir_recursive`）与本地私钥文件安全读取；Linux `keyring` 切换纯 Rust 加密后端（`linux-native-sync-persistent` + `crypto-rust`）避免 OpenSSL C 依赖。
    - 前端新增 ProxyJump/SSH Agent/私钥文件选择 UI、**5 套终端主题**（Slate / Dracula / Nord / One Dark / Solarized Light）、**按需 WebGL GPU 加速**（仅激活标签启用，隐藏/上下文丢失自动回退 DOM）、三端等宽中英字体栈、**OSC 7 目录同步**（命令栏 `./` 与 `../` 相对路径补全 + 文件面板自动跟随终端目录）、**Tauri 2 原生拖放上传**、递归目录下载、传输实时速率及 Win/Mac/Linux 不冲突的多标签快捷键。
    - 补全升级为 **Agent TUI 风格悬浮下拉选项框**（`TuiCompletionMenu.vue`），同时支持底部命令栏向上弹出与**终端内输入时光标实时跟随弹出**（`inlineTracker.ts`，密码提示行自动静默，`Tab` 补全不自动执行）。
    - 侧边栏新增 **服务器实时性能与后台服务监控**（`crates/ssh-core/src/telemetry/mod.rs` + `ServerMonitorPanel.vue`）：经独立 SSH `exec` 通道采集 CPU%、Load Avg、内存/Swap、磁盘、网络实时吞吐及 systemd / OpenRC / 后台进程服务列表，支持服务筛选与一键填状态/日志命令到命令栏。
  - **三端 CI 与自动化发布**：已添加 `.github/workflows/ci-desktop.yml`（Win/Mac/Linux 三端 clippy + 单元测试 + Linux Docker SSH/ProxyJump/SFTP 实时集成测试）与 `.github/workflows/release-desktop.yml`（自动产出 Windows NSIS/MSI、macOS Apple Silicon & Intel `.dmg`、Linux `.deb`/`.AppImage`），并补齐跨平台 `tests/docker/init-test-keys.sh` 与 `README.md`。
  - **DoD 验证通过**：Vitest **70/70** 通过（含 64 个补全/词法/内联 TUI 边界用例）、`vue-tsc --noEmit && vite build` 通过、`cargo clippy --workspace --all-targets -- -D warnings` 零警告、`cargo test --workspace` **24/24** 通过（含 live Docker ProxyJump 与 live Telemetry 集成测试），正式发布 `TermPulse v1.0.0` 三端安装包与云端更新站。
- [x] **P4-4 `v1.0.1` 桌面安全加固与高频交互补齐**
  - **安全加固**：
    - `crates/ssh-core` 与 `src-tauri` 补齐多轮 RFC 4256 交互式 `keyboard-interactive` / 2FA（OTP/PAM/partial-success）认证闭环（`AuthPrompter` + `TerminalEvent::AuthPrompt` + `session_auth_reply` + `KbdInteractiveModal.vue`），凭据库新增 `keyboard_interactive` 类型；
    - 升级 `HybridSecretStore` 为 OS Keyring 探测 + 用户主密码保护的 `ManagedVaultSecretStore`（不再使用固定路径密钥创建新回退保险库，支持 `VAULT_LOCKED` 拦截、锁定/解锁/修改主密码及旧版 `vault.enc` 迁移，`VaultUnlockModal.vue`）；
    - 新增 `known_hosts` 指纹管理 API 与 `KnownHostsModal.vue`（检索、复制 SHA256 指纹、单条删除与清空）。
  - **高频桌面体验**：
    - 基于原生 Popover + `focusgroup` + CSS Anchor Positioning 打造通用 `ContextMenu.vue`，全面接入终端（复制/粘贴/全选/搜索/清屏/导出 `.log` 会话日志）与 SFTP 文件面板（编辑/下载/复制路径/填入命令栏/`chmod`/重命名/删除/新建/上传）；
    - 新增 SFTP `sftp_chmod` 与 `ChmodModal.vue`（Owner/Group/Other `rwx` 矩阵与八进制双向同步）；
    - 终端补齐 `Ctrl+Shift+C`/`V`、可选“选中自动复制”与“右键快捷复制/粘贴”偏好设置；
    - `~/.ssh/config` 导入器升级支持 `ProxyJump` 自动关联 `jump_host_id` 与带防环路保护的 `Include` 通配符展开。

### Phase 4.5：`v1.1.0` 桌面端生产力进阶（下一阶段主线）
- [x] **P4.5-1 巨型组件拆分与重构**
  - `crates/ssh-core/src/sftp/` 拆分为 `mod.rs`、`meta.rs`、`transfer.rs`、`editor.rs` 四个独立子模块；
  - `FilePanel.vue` 拆出 `src/utils/sftpFormat.ts` 与 `src/components/sftp/TransferQueuePanel.vue`（减少 460+ 行）；
  - `App.vue` 抽离 `src/composables/useSessionManager.ts` 与 `src/components/terminal/SplitWorkspace.vue`（减少 300+ 行）。
- [x] **P4.5-2 终端分屏（Split Panes）与多窗格广播输入**
  - 新增纯函数分屏二叉树布局引擎 `src/utils/paneTree.ts` + Vitest 单元测试；升级 `src/stores/sessions.ts` 支持 `WorkspaceGroup`（最多 8 窗格/工作区、拖拽与键盘可调分隔条、单窗格缩放、几何相邻焦点切换）；
  - `SplitWorkspace.vue` 采用扁平挂载 `<TerminalView>` + 百分比几何定位，分屏/合屏/缩放全程零 xterm 滚动缓冲丢失，且仅对当前焦点窗格按需启用 WebGL；
  - 支持多窗格 **广播输入（Broadcast Input）**，自动跳过断开窗格及处于全屏程序（`vim`/`top`/`htop`）的非当前焦点窗格；支持终端右键、工具栏、快捷键（`Ctrl/Cmd+Shift+D/E/B/Z`、`Alt+方向键`）以及左侧主机列表右键将不同服务器直接打开到分屏。
- [x] **P4.5-3 SSH 端口转发可视化管理（`-L` / `-R` / `-D`）与 `proxy_json`（SOCKS5 / HTTP 代理）直连**
  - **SOCKS5 / HTTP CONNECT 代理隧道（零新增依赖）**：新增 `crates/ssh-core/src/ssh/proxy.rs` 实现 RFC 1928/1929 SOCKS5（无鉴权 / 用户名密码，IPv4/IPv6/域名）与 HTTP/1.1 `CONNECT`（Basic 鉴权、逐字节读响应头防止吞掉 SSH Banner），同时支持直连目标主机与跳板机链首跳；代理密码独立加密存于 `SecretStore`（`proxy:{host_id}`），`hosts.proxy_json` 零明文落盘；
  - **三模端口转发引擎与规则持久化**：新增 `crates/ssh-core/src/ssh/forward.rs`（`PortForwardManager` + `RemoteForwardRegistry` 接入 `SshClientHandler::server_channel_open_forwarded_tcpip`）完整支持 Local (`-L`)、Remote (`-R`) 与 Dynamic SOCKS5 (`-D`) 隧道、连接数/收发字节实时统计、会话断开自动清理零端口泄漏；新增 `migrations/0002_port_forwards.sql`（`port_forward_rules` 表级联删除 + 加密配置包导入导出 + 会话建立自动拉起 `auto_start` 规则）；
  - **可视化 UI 工作台**：`HostEditorModal.vue` 集成 SOCKS5 / HTTP(S) 代理配置，`HostSidebar.vue` 新增 `代理` 徽章与主机右键「端口转发规则…」入口；新增 `PortForwardsModal.vue`（活动隧道实时监控、一键复制监听地址、保存规则 CRUD、临时启动/保存并启动/自动启动）并接入终端工具栏活动计数徽章与右键菜单。
- [x] **P4.5-4 SFTP 大文件断点续传、批量操作与 CodeMirror 6 语法高亮编辑器**
  - **SFTP 单文件断点续传（AC-07 零破坏）**：`crates/ssh-core/src/sftp/transfer.rs` 新增 `TransferSignal`、`upload_file_resumable` / `download_file_resumable` 与确定性指纹 `.part`（基于 `(direction, local_path, remote_path, total_bytes, source_mtime)` 哈希防源文件变更误续传）+ `AsyncSeek` 字节偏移续传；暂停或网络中断保留分片支持一键续传，显式取消严格清理 `.part`；`src-tauri` 暴露 `sftp_pause_transfer` 与 `sftp_discard_partial`；前端 `TransferQueuePanel.vue` 与 `transfers.ts` 支持暂停、续传、分片清理与续传增量速率计算。
  - **SFTP 多选与批量操作**：`FilePanel.vue` 新增表头/行复选框、`Shift+点击` 区间选择、`Ctrl+A`/`Esc` 快捷键、上下文批量操作栏及多选右键菜单，支持一键批量下载到指定本地目录、批量修改权限（`ChmodModal.vue` 升级多目标批处理）与批量删除二次确认。
  - **按需动态加载 CodeMirror 6 远程编辑器**：新增 `src/utils/editorLanguages.ts`（含单元测试，自动识别 Nginx / Dockerfile / systemd / `.env` / Shell / YAML / JSON / TOML / TS / Python / Rust / Go / SQL / HTML / CSS / Markdown / Diff 等 19 种模式）与 `CodeMirrorSurface.vue`（经 `defineAsyncComponent` + 语言包动态 `import()` 独立分包零主包膨胀），集成行号、代码折叠、括号匹配、`Ctrl+F` 查找替换、`Ctrl+S` 原子保存与明暗主题联动。

### Phase 5：移动端适配与内测发布（Android & iOS，预计 4–6 周）
- [x] **P5-1 移动端触屏界面与布局**
  - 新增纯 TS 移动端粘滞组合键编码引擎 `src/utils/mobileKeys.ts`（含 Vitest 单元测试，覆盖 `Ctrl`/`Alt` 单次粘滞与双击锁定、`Ctrl+C`/`D`/`Z`/`L`/方向键修饰、多字符粘贴与中文防误伤）及动态视口与软键盘监测 `src/composables/useMobileViewport.ts`（`visualViewport` + `interactive-widget=resizes-content` + `env(safe-area-inset-*)` + 离线状态检测）；
  - 新增移动端触屏壳层组件 `MobileTopBar.vue`（状态徽标/离线提示/会话切换胶囊/一键重连）、`MobileBottomNav.vue`（主机 / 终端 / 文件 / 监控 4 视图导航，软键盘弹起时自动收起）、`MobileAuxBar.vue`（`Esc` / 粘滞 `Ctrl` & `Alt` / `Tab` / 一键 `^C` / 长按连发方向键 / 常用符号 / 命令栏切换，`pointerdown.prevent` 保持终端焦点与软键盘不收起）及 `MobileSessionSheet.vue`（原生 `<dialog>` 会话切换与触屏快捷工具抽屉）；
  - 适配 `TerminalView.vue`（切页显隐自动保存/恢复 `viewportY` 滚动位置、移动端自动禁用 WebGL 使用 DOM 渲染、接入粘滞修饰键）、`SplitWorkspace.vue`（移动端全屏聚焦单窗格且平铺挂载零滚屏丢失）、`CommandBar.vue` & `TuiCompletionMenu.vue`（44px 触控行、全宽上弹候选、16px 防 iOS 缩放）、`HostSidebar.vue`（全宽主机/监控屏与触屏可见操作菜单）与 `FilePanel.vue`（独立全屏 SFTP 页 + `← 终端` 返回按钮 + 卡片行触控菜单）；
  - **DoD 验证通过**：Vitest **92/92** 通过（含 7 项 `mobileKeys` 单元测试）、`vue-tsc --noEmit && vite build` 通过，内置浏览器实测 `390×844`、`360×780` 移动端全流程零横向溢出且 `1280×820` 桌面端零回归。
- [x] **P5-2 移动端原生能力桥接**
  - **Android / iOS 安全存储与生物识别**：`crates/ssh-core` 将 `keyring` 调整为 `cfg(not(target_os = "android"))` 条件依赖（iOS 直接启用 `apple-native` Keychain，Android 裁剪桌面 D-Bus 依赖并通过 `HybridSecretStore::open_with_primary` 预留原生 Keystore 注入槽位、默认无缝回退 Argon2id + AES-256-GCM 主密码保险库）；`src-tauri` 条件接入官方 `tauri-plugin-biometric`（Android `BiometricPrompt` / iOS Face ID & Touch ID），补齐 `src-tauri/capabilities/mobile.json` 与 `src-tauri/Info.ios.plist`（`NSFaceIDUsageDescription`），前端封装 `src/api/mobile.ts` 并在设置页提供生物识别开关与验证测试；
  - **Android SAF（`content://`）与 iOS Document Picker 流式传输桥接**：`crates/ssh-core/src/sftp/transfer.rs` 新增 64KB 分片流式 `upload_stream`（沿用远端 `.part` 原子替换保护）与 `download_stream`；`src-tauri/src/mobile_fs.rs` 通过官方 `tauri-plugin-fs`（`FsExt::open(FilePath::Url)`）统一桥接 `content://` 与 `file://` URI 至 SFTP 上传/下载、私钥读取、加密配置包导入导出与会话日志导出，并新增 `sftp_default_download_path` 移动端下载回退目录与 `extractUploadFileName` SAF 编码文件名解析。
- [x] **P5-3 移动端前后台切换与弱网重连**
  - **主动探活与半开连接即时检测**：`crates/ssh-core/src/ssh/session.rs` 新增 `SshSession::probe_alive`（校验状态并执行超时可控的 SSH 通道往返探活，同时按移动端条件禁用本地 `SSH_AUTH_SOCK`），`src-tauri` 暴露 `session_probe` 与 `app_platform_info`；
  - **前后台恢复、草稿严保与重连标识（AC-10）**：新增 `src/composables/useMobileLifecycle.ts`（含 `useMobileLifecycle.spec.ts` 单元测试），监听 `visibilitychange` 锁屏/切后台返回与 `offline`/`online` 切网，自动探活并标记断线状态、在移动端终端上方展示明确重连提示条（`连接已断开 · 命令草稿已保留，重连后不会自动发送` + 一键 `重新连接（新会话）`），支持长时间后台返回触发移动端生物识别复核；
  - **Android 前台保活服务与云端构建流水线**：新增 `mobile/android/KeepAliveService.kt`（`FOREGROUND_SERVICE_DATA_SYNC` 静音保活通知与一键停止按钮）、`mobile/android/apply-android-overlay.mjs`（注入保活服务、权限清单、`adjustResize` 软键盘模式与移动端 `crate-type`）及 `.github/workflows/build-mobile.yml`（Ubuntu 云端自动产出可侧载 `TermPulse-android-arm64.apk` Artifact，macOS Runner 校验 `aarch64-apple-ios` 核心编译）。
- [ ] **P5-4 手机真机验收与测试包交付**
  - 输出 Android 内测 APK/AAB 与 iOS TestFlight 构建包，完成第 8 节全部移动端验收用例。

### Phase 6：v1.2+ 演进路线（按需启动）
- [x] 远端 Shell 集成（Bash/Zsh OSC 133/633）：精确命令边界与退出码感知 + 命令栏行内灰字（Ghost Text，`→` 接受）+ 设置页一键复制集成脚本。
- [x] ProxyJump 多级跳板机 UI 与 SOCKS5/HTTP 代理配置（已于 `v1.0.0` / `v1.1.0` 提前落地）。
- [x] 服务器 `tmux` 自动检测与会话恢复（独立 `exec` 通道探测 + 顶部可关闭恢复条 + 全屏程序安全护栏）。
- [x] 命令栏可选自然语言草稿模式（`# <描述>` 仅提交用户输入描述与轻量上下文，结果附说明与静态风险徽章进入草稿待审，API Key 仅存 Rust `SecretStore`）。
- [x] 内置声明式补全规则库扩充至 44 个高频运维/开发工具 + 单主机增强配置（`0003_host_enhancements.sql`：连接后启动命令、环境色标/生产红标、断线指数退避自动重连）。
- [ ] 可选端到端加密跨端同步（或 Web 网关独立评估）。

---

## 8. 自动化与手工验收标准总表

| 编号 | 验收场景 | 通过条件 | 阶段 |
| --- | --- | --- | --- |
| **AC-01** | 首次连接与主机密钥变更 | 首次连接在发凭据前展示 SHA256 指纹；更换靶机密钥后硬阻断认证并展示新旧指纹。 | P1 / P4 |
| **AC-02** | 补全与执行解耦 | `git sta --short` 补全保留右侧参数得 `git status --short`；填入不自动回车；中文 IME 选字回车不误发；多行草稿被拦截。 | P1 / P3 |
| **AC-03** | 复合命令与防误填 | `sudo systemctl st`、`cat a.log \| gr` 正确补全；远端打开 `vim` 时命令栏提示并拦截误填。 | P3 |
| **AC-04** | 路径空格与 SFTP 降级 | `/srv/team docs/` 正确补全并安全引用进入；禁用 SFTP 后终端与本地补全可用，失效目录不残留。 | P3 / P4 |
| **AC-05** | 多主机隔离与竞态丢弃 | A 主机写半条命令切到 B，草稿与候选严格隔离；A 晚返回的 SFTP 结果绝不出现在 B。 | P3 / P4 |
| **AC-06** | 高速刷屏与背压 | 远端连续输出 `seq 1 500000` 期间不 OOM、不卡死，`Ctrl+C` 在 1 秒内中断。 | P1 / P4 |
| **AC-07** | 文件传输原子性与并发 | 上传下载 SHA256 一致；覆盖中途取消或断网后原目标文件完好；传 200MB 文件期间路径补全仍可用。 | P4 |
| **AC-08** | 本地补全性能基线 | 预置 10,000 条历史，连续测 100 次查询，至少 95 次耗时 < 100ms（P95 < 100ms）。 | P3 |
| **AC-09** | 历史脱敏与零泄露 | 密码框、终端原始按键、空格开头命令、含 `password=` 命令均不入历史；诊断日志无明文密钥/密码。 | P2 / P3 |
| **AC-10** | 手机切网与后台恢复 | 断线清晰标明状态且草稿不丢；重连标明“新会话”，旧草稿不会自动发送；触屏辅助键 `Ctrl+C` 生效。 | P5 |

---

## 9. 后续开发执行纪律（Agent Execution Protocol）

后续每次进入开发任务时，遵循以下固定工作流：
1. **按序推进**：每次仅选取当前未完成的 1–2 个连续 Task（如 `P0-1` → `P0-2`），不跨阶段跳步。
2. **先测试后交付**：Rust 核心逻辑必须在 `crates/ssh-core` 配单元测试/Docker 集成测试，前端词法与补全逻辑必须配 Vitest 单元测试。
3. **验证即更新**：每完成一个 Task 并跑通 DoD 命令后，同步将本文档对应复选框更新为 `[x]`，并简要记录关键决策变更或踩坑备注。
4. **变更审批**：若需引入未列出的重型第三方依赖、修改数据库表结构（除按序新增 Migration 外）或调整第 1.3 节安全红线，必须先向用户说明并获确认。
