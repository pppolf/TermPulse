# TermPulse UI 风格指南

本文件是桌面端前端（Vue 3 + Tauri）的视觉规范。所有组件都应遵循这里的约定，避免在各自的 scoped CSS 里重复造按钮、输入框、弹窗样式。

## 1. 设计方向

- **定位**：面向开发者 / 运维的专业终端工具。克制、紧凑、高信息密度，参考 Linear / Warp / Termius 的质感。
- **默认深色**，支持浅色与“跟随系统”（`useAppStore().appearance`，写入 `<html data-theme>`）。
- **图标优先**：工具栏、行内操作一律使用 [Lucide](https://lucide.dev) 图标（`@lucide/vue`），配 `title` + `aria-label`；不要再使用 `✎ × ⚡ ▸ ▾ +` 之类的 Unicode 字符当图标。
- **层级靠背景明度与 1px 边框区分**，阴影只给浮层（弹窗 / 菜单 / 下拉）。
- **字体**：UI 用 Inter Variable（中文回落到 PingFang / 微软雅黑），代码、路径、主机地址、数字指标用 JetBrains Mono Variable（`var(--font-mono)`，数字建议加 `font-variant-numeric: tabular-nums`）。

## 2. Design Tokens（`src/styles/tokens.css`）

| 类别 | Token |
| --- | --- |
| 背景 | `--bg-page`（应用底色/顶栏）`--bg-surface`（侧栏、面板）`--bg-elevated`（卡片、次级按钮）`--bg-overlay`（弹窗、菜单）`--bg-sunken`（凹陷区域、分段控件底）`--bg-input` `--bg-terminal` |
| 交互态 | `--bg-hover` `--bg-active`（半透明叠加，任何背景上都可用） |
| 边框 | `--border-subtle`（内部分隔线）`--border-color`（默认）`--border-strong`（hover） |
| 文本 | `--text-primary` `--text-secondary` `--text-muted` `--text-faint` |
| 强调色 | `--accent`（文字/图标用）`--accent-solid`(+`-hover`)（实心按钮背景）`--accent-soft` `--accent-soft-strong`（选中/高亮底色）`--accent-contrast`（实心按钮上的文字）`--ring`（焦点光环） |
| 状态 | `--success` `--success-bg` `--warn` `--warn-bg` `--danger` `--danger-solid` `--danger-bg` `--danger-border` `--info` |
| 字号 | `--fs-2xs 10.5` `--fs-xs 11` `--fs-sm 12` `--fs-md 13（正文）` `--fs-lg 14` `--fs-xl 16（弹窗标题）` `--fs-2xl 20` `--fs-3xl 26` |
| 圆角 | `--radius-xs 4` `--radius-sm 6` `--radius-md 8（控件）` `--radius-lg 12（弹窗、卡片）` `--radius-full` |
| 尺寸 | `--control-h-sm 26` `--control-h 30` `--control-h-lg 36` |
| 阴影 | `--shadow-xs` `--shadow-sm` `--shadow-md`（菜单）`--shadow-lg`（弹窗） |
| 动效 | `--ease-out` `--dur-fast 110ms` `--dur 170ms` `--dur-slow 260ms` |

> 规则：**不要写死颜色值**（终端配色等确实需要固定值的地方除外）；不要用 `rem` 字号，统一使用 `--fs-*`。
> 实心按钮背景用 `--accent-solid`，**不要**用 `background: var(--accent)`（深色模式下 `--accent` 是浅色文字色）。

## 3. 全局组件类（`src/styles/components.css`）

### 按钮
```html
<button class="btn btn-primary">保存</button>
<button class="btn">取消</button>                         <!-- 次级（默认） -->
<button class="btn btn-ghost btn-sm">更多</button>
<button class="btn btn-danger">删除</button>
<button class="btn btn-danger-ghost btn-icon btn-sm" title="删除" aria-label="删除"><Trash2 /></button>
<button class="btn btn-ghost btn-icon" title="设置" aria-label="设置"><Settings /></button>
```
- 图标直接作为子元素即可，`.btn > svg` 会自动设为 15px（`btn-sm` 下 14px）。
- 切换型按钮用 `aria-pressed="true"`，`.btn-ghost[aria-pressed=true]` 自带选中态。

### 表单
- 原生 `input / select / textarea` 已全局美化（高度 30px、圆角 8px、聚焦光环、select 自带下拉箭头），**组件内不要再写这些控件的基础样式**。如需完全自定义，加 `class="bare"` 退出。
- 字段结构：
```html
<div class="field">
  <label for="x">主机地址</label>
  <input id="x" />
  <p class="field-hint">支持 IP 或域名</p>
</div>
<div class="field-row"> …多个 .field 自动网格… </div>
```
- 带前置图标的输入框：`<div class="input-icon-wrap"><Search /><input type="search" /></div>`
- 输入框 + 按钮：`<div class="input-group"><input /><button class="btn">…</button></div>`
- 单选组 → 分段控件（保持 input/label 交替顺序）：
```html
<div class="segmented" role="radiogroup">
  <input id="a" type="radio" name="g" value="1" v-model="v" /><label for="a"><Lock /> 密码</label>
  <input id="b" type="radio" name="g" value="2" v-model="v" /><label for="b"><KeyRound /> 私钥</label>
</div>
```
- 复选框：`<div class="check-row"><input type="checkbox" id="c" /><label for="c">标题<small>说明文字</small></label></div>`

### 展示
- `.badge`（+`-accent/-success/-warn/-danger`，`.badge-pill`）
- `.kbd`：快捷键 `<kbd class="kbd">Ctrl</kbd>`
- `.status-dot[data-state=connected|connecting|authenticating|verifying_host_key|disconnected|error]`
- `.callout`（+`-info/-warn/-danger/-success`），首个子元素可放图标
- `.err-msg`、`.section-title`（小号大写分组标题）、`.empty-state > .empty-icon + p`、`.list > li`
- `.meter[data-level=warn|danger]` + `style="--value: 42%"`
- `.spin`：给 `LoaderCircle` 等加旋转

### 弹窗
```html
<dialog class="modal-dialog [modal-sm|modal-lg|modal-xl]">
  <header class="modal-header">
    <div class="modal-header-icon is-accent"><Zap /></div>      <!-- 可选 -->
    <div class="modal-heading">
      <h1 class="modal-title">快速连接</h1>
      <p class="modal-subtitle">临时会话，不会保存到主机列表</p>
    </div>
    <button type="button" class="btn btn-ghost btn-icon btn-sm modal-close" aria-label="关闭" @click="…"><X /></button>
  </header>
  <form class="modal-form"> …字段…
    <footer class="actions"> <button class="btn">取消</button><button class="btn btn-primary">确定</button> </footer>
  </form>
</dialog>
```
- 进出场动画、遮罩模糊均已全局实现（`@starting-style` + `transition-behavior: allow-discrete`）。
- `footer.actions` 放在 `.modal-form / .modal-body` 内部时会吸底并铺满宽度；放在外部时用 `.modal-actions`。

## 4. 图标约定（@lucide/vue）

`import { Plus, X, Pencil, Trash2 } from "@lucide/vue";` 注意 1.x 版本有部分改名（例如 `Home` → `House`），不确定时先在 `node_modules/@lucide/vue/dist/lucide-vue.d.ts` 里搜索 `declare const 名称`。

| 语义 | 图标 |
| --- | --- |
| 新建 / 关闭 / 编辑 / 删除 | `Plus` `X` `Pencil` `Trash2` |
| 快速连接 / 主机 / 终端 | `Zap` `Server` `SquareTerminal` |
| 凭据 / 密码 / 指纹 / 安全 | `KeyRound` `Lock` `FingerprintPattern` `ShieldCheck` `ShieldAlert` |
| 收藏 / 历史 / 导入导出 / 设置 | `Star` `History` `ArrowDownUp` `Settings` |
| 文件 | `Folder` `FolderOpen` `File` `FileText` `Upload` `Download` `ArrowUp` `House` `RefreshCw` |
| 面板 | `PanelLeft` `PanelBottom` `Maximize2` `Minimize2` `ChevronDown` `ChevronRight` |
| 监控 | `Activity` `Cpu` `MemoryStick` `HardDrive` `Network` `Gauge` `Pause` `Play` |
| 提示 | `Info` `TriangleAlert` `CircleAlert` `CircleCheck` `LoaderCircle` |

尺寸：行内 14–15px（由 `.btn` 自动控制）；独立使用时通过 CSS 设置 `width/height`，或 `:size="16"`。描边默认 2，可在密集处使用 `:stroke-width="1.75"`。
