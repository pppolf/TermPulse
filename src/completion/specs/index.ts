import { extractCursorContext, type CompletionCandidate } from "../draft";

export interface FlagSpec {
  name: string;
  description: string;
  values?: string[];
}

export interface SubcommandSpec {
  name: string;
  description: string;
  subcommands?: SubcommandSpec[];
  flags?: FlagSpec[];
  expectsPath?: boolean;
}

export interface CommandSpec {
  name: string;
  description: string;
  subcommands?: SubcommandSpec[];
  flags?: FlagSpec[];
  expectsPath?: boolean;
}

export const BUILTIN_COMMAND_SPECS: CommandSpec[] = [
  {
    name: "git",
    description: "分布式版本控制",
    subcommands: [
      {
        name: "status",
        description: "查看工作区状态",
        flags: [
          { name: "--short", description: "精简状态输出" },
          { name: "--branch", description: "显示分支信息" },
          { name: "-sb", description: "精简输出含分支" },
        ],
      },
      {
        name: "stash",
        description: "暂存本地改动",
        subcommands: [
          { name: "push", description: "暂存当前更改" },
          { name: "pop", description: "恢复并移除最新暂存" },
          { name: "list", description: "查看暂存列表" },
          { name: "apply", description: "应用暂存但不删除" },
          { name: "drop", description: "删除暂存项" },
        ],
      },
      { name: "switch", description: "切换分支", flags: [{ name: "-c", description: "创建并切换分支" }] },
      { name: "checkout", description: "检出分支或文件", flags: [{ name: "-b", description: "创建并检出分支" }] },
      { name: "add", description: "添加文件到暂存区", flags: [{ name: "-A", description: "添加全部改动" }, { name: "-p", description: "交互式分块暂存" }], expectsPath: true },
      { name: "commit", description: "提交暂存改动", flags: [{ name: "-m", description: "提交说明" }, { name: "--amend", description: "修改最近一次提交" }, { name: "-am", description: "暂存并提交已跟踪文件" }] },
      { name: "diff", description: "查看差异", flags: [{ name: "--staged", description: "查看暂存区差异" }, { name: "--stat", description: "仅显示统计" }] },
      { name: "log", description: "查看提交日志", flags: [{ name: "--oneline", description: "单行输出" }, { name: "--graph", description: "绘制分支图" }, { name: "-n", description: "限制条数" }, { name: "--stat", description: "显示变更文件" }] },
      { name: "pull", description: "拉取远端分支", flags: [{ name: "--rebase", description: "以变基方式合并" }] },
      { name: "push", description: "推送本地提交", flags: [{ name: "-u", description: "绑定上游分支" }, { name: "--force-with-lease", description: "安全强推" }] },
      { name: "fetch", description: "拉取远端引用", flags: [{ name: "--all", description: "拉取所有远端" }, { name: "--prune", description: "清理已删除远端分支" }] },
      { name: "branch", description: "管理分支", flags: [{ name: "-a", description: "查看全部本地与远端分支" }, { name: "-d", description: "删除已合并分支" }, { name: "-vv", description: "显示上游与最新提交" }] },
      { name: "rebase", description: "变基分支", flags: [{ name: "--continue", description: "继续变基" }, { name: "--abort", description: "中止变基" }] },
      { name: "merge", description: "合并分支", flags: [{ name: "--no-ff", description: "禁用快进合并" }, { name: "--abort", description: "中止合并" }] },
      { name: "reset", description: "重置指针", flags: [{ name: "--soft", description: "保留暂存区和工作区" }, { name: "--hard", description: "丢弃工作区改动" }] },
      { name: "remote", description: "管理远端仓库", flags: [{ name: "-v", description: "查看远端地址" }] },
      { name: "tag", description: "管理标签", flags: [{ name: "-l", description: "列出标签" }] },
    ],
    flags: [
      { name: "--short", description: "精简输出" },
      { name: "--oneline", description: "单行格式" },
      { name: "--stat", description: "显示变更统计" },
    ],
  },
  {
    name: "ls",
    description: "列出目录内容",
    expectsPath: true,
    flags: [
      { name: "-la", description: "长格式含隐藏文件" },
      { name: "-lh", description: "可读文件大小" },
      { name: "-ltr", description: "按修改时间倒序" },
      { name: "-R", description: "递归列出子目录" },
    ],
  },
  { name: "cd", description: "切换工作目录", expectsPath: true },
  {
    name: "cat",
    description: "查看文件内容",
    expectsPath: true,
    flags: [
      { name: "-n", description: "显示行号" },
      { name: "-A", description: "显示不可见字符" },
    ],
  },
  {
    name: "grep",
    description: "文本搜索",
    expectsPath: true,
    flags: [
      { name: "-rn", description: "递归搜索并显示行号" },
      { name: "-i", description: "忽略大小写" },
      { name: "-E", description: "扩展正则表达式" },
      { name: "-v", description: "反向匹配" },
      { name: "-C", description: "显示上下文行数" },
      { name: "--color=auto", description: "高亮匹配词" },
    ],
  },
  {
    name: "find",
    description: "查找文件与目录",
    expectsPath: true,
    flags: [
      { name: "-name", description: "按文件名匹配" },
      { name: "-iname", description: "忽略大小写按名匹配" },
      { name: "-type", description: "按类型(f/d/l)匹配", values: ["f", "d", "l"] },
      { name: "-maxdepth", description: "最大递归深度" },
      { name: "-mtime", description: "按修改天数筛选" },
      { name: "-size", description: "按大小筛选" },
    ],
  },
  {
    name: "tail",
    description: "查看文件末尾",
    expectsPath: true,
    flags: [
      { name: "-f", description: "持续追踪日志新增" },
      { name: "-F", description: "追踪含日志轮转" },
      { name: "-n", description: "指定显示行数" },
    ],
  },
  {
    name: "head",
    description: "查看文件开头",
    expectsPath: true,
    flags: [
      { name: "-n", description: "指定显示行数" },
      { name: "-c", description: "指定显示字节数" },
    ],
  },
  {
    name: "systemctl",
    description: "systemd 服务管理",
    subcommands: [
      { name: "status", description: "查看服务运行状态" },
      { name: "start", description: "启动服务" },
      { name: "stop", description: "停止服务" },
      { name: "restart", description: "重启服务" },
      { name: "reload", description: "热重载配置" },
      { name: "enable", description: "设置开机自启" },
      { name: "disable", description: "取消开机自启" },
      { name: "daemon-reload", description: "重载 unit 配置" },
      { name: "list-units", description: "列出已加载单元" },
      { name: "is-active", description: "检查服务是否活跃" },
    ],
    flags: [
      { name: "--no-pager", description: "禁用分页直接输出" },
      { name: "--user", description: "用户级 systemd" },
      { name: "--type=service", description: "仅筛选 service 单元" },
    ],
  },
  {
    name: "journalctl",
    description: "查看 systemd 日志",
    flags: [
      { name: "-u", description: "按 unit 服务名过滤" },
      { name: "-f", description: "持续追踪新日志" },
      { name: "-n", description: "显示最近 N 行" },
      { name: "-xe", description: "跳至末尾并附带说明" },
      { name: "--since", description: "起始时间（如 \"1 hour ago\"）" },
      { name: "--no-pager", description: "不启用分页" },
    ],
  },
  {
    name: "docker",
    description: "Docker 容器管理",
    subcommands: [
      { name: "ps", description: "列出容器", flags: [{ name: "-a", description: "含已停止容器" }, { name: "--format", description: "自定义输出格式" }] },
      { name: "logs", description: "查看容器日志", flags: [{ name: "-f", description: "持续追踪" }, { name: "--tail", description: "最后 N 行" }, { name: "-t", description: "显示时间戳" }] },
      { name: "exec", description: "进入容器执行命令", flags: [{ name: "-it", description: "交互式终端" }, { name: "-u", description: "指定用户" }] },
      {
        name: "compose",
        description: "Docker Compose 编排",
        subcommands: [
          { name: "up", description: "启动服务栈", flags: [{ name: "-d", description: "后台运行" }, { name: "--build", description: "重建镜像" }] },
          { name: "down", description: "停止并清理服务栈", flags: [{ name: "-v", description: "同时删除卷" }] },
          { name: "ps", description: "查看编排容器状态" },
          { name: "logs", description: "查看服务日志", flags: [{ name: "-f", description: "追踪日志" }, { name: "--tail", description: "尾部行数" }] },
          { name: "restart", description: "重启服务" },
          { name: "pull", description: "拉取最新镜像" },
          { name: "build", description: "构建服务镜像" },
        ],
        flags: [{ name: "-f", description: "指定 compose 文件" }],
      },
      { name: "images", description: "列出本地镜像" },
      { name: "restart", description: "重启容器" },
      { name: "stop", description: "停止容器" },
      { name: "rm", description: "删除容器", flags: [{ name: "-f", description: "强制删除" }] },
      { name: "inspect", description: "查看对象详情" },
      { name: "stats", description: "实时资源监控", flags: [{ name: "--no-stream", description: "仅采集一次" }] },
      { name: "system", description: "系统清理与状态", subcommands: [{ name: "df", description: "查看磁盘占用" }, { name: "prune", description: "清理未用资源" }] },
    ],
  },
  {
    name: "kubectl",
    description: "Kubernetes 集群管理",
    subcommands: [
      { name: "get", description: "查看资源列表", subcommands: [{ name: "pods", description: "Pod 列表" }, { name: "svc", description: "Service 列表" }, { name: "deploy", description: "Deployment 列表" }, { name: "nodes", description: "节点列表" }, { name: "events", description: "集群事件" }] },
      { name: "describe", description: "查看资源详情" },
      { name: "logs", description: "查看 Pod 日志", flags: [{ name: "-f", description: "持续追踪" }, { name: "--tail=100", description: "尾部 100 行" }, { name: "-c", description: "指定容器" }] },
      { name: "exec", description: "在容器中执行命令", flags: [{ name: "-it", description: "交互式终端" }] },
      { name: "apply", description: "应用配置清单", flags: [{ name: "-f", description: "指定 YAML 文件" }], expectsPath: true },
      { name: "delete", description: "删除资源" },
      { name: "rollout", description: "滚动发布管理", subcommands: [{ name: "status", description: "查看发布进度" }, { name: "restart", description: "触发滚动重启" }, { name: "undo", description: "回滚上一版" }] },
      { name: "top", description: "查看资源使用", subcommands: [{ name: "pods", description: "Pod CPU/内存" }, { name: "nodes", description: "节点 CPU/内存" }] },
    ],
    flags: [
      { name: "-n", description: "指定命名空间" },
      { name: "-A", description: "所有命名空间" },
      { name: "-o", description: "输出格式", values: ["wide", "yaml", "json"] },
    ],
  },
  {
    name: "tar",
    description: "归档与压缩",
    expectsPath: true,
    flags: [
      { name: "-czvf", description: "打包并 gzip 压缩" },
      { name: "-xzvf", description: "解压 .tar.gz" },
      { name: "-tzvf", description: "列出归档内容" },
      { name: "-C", description: "指定解压目录" },
    ],
  },
  {
    name: "chmod",
    description: "修改文件权限",
    expectsPath: true,
    flags: [
      { name: "+x", description: "添加可执行权限" },
      { name: "600", description: "仅所有者读写（私钥推荐）" },
      { name: "644", description: "所有者读写、其他只读" },
      { name: "755", description: "标准目录/脚本权限" },
      { name: "-R", description: "递归修改" },
    ],
  },
  {
    name: "chown",
    description: "修改文件所有者",
    expectsPath: true,
    flags: [{ name: "-R", description: "递归修改" }],
  },
  {
    name: "ps",
    description: "查看进程状态",
    flags: [
      { name: "aux", description: "查看所有进程完整信息" },
      { name: "-ef", description: "标准全格式进程列表" },
      { name: "--sort=-%mem", description: "按内存占用降序" },
      { name: "--sort=-%cpu", description: "按 CPU 占用降序" },
    ],
  },
  {
    name: "ss",
    description: "查看网络连接与端口",
    flags: [
      { name: "-tulpn", description: "查看所有 TCP/UDP 监听端口及进程" },
      { name: "-antp", description: "查看全部 TCP 连接" },
      { name: "-s", description: "连接摘要统计" },
    ],
  },
  {
    name: "curl",
    description: "HTTP 请求调试",
    flags: [
      { name: "-I", description: "仅获取响应头" },
      { name: "-L", description: "跟随重定向" },
      { name: "-sS", description: "静默模式但保留错误" },
      { name: "-v", description: "详细握手与头信息" },
      { name: "-X", description: "指定 HTTP 方法", values: ["GET", "POST", "PUT", "DELETE"] },
      { name: "-H", description: "添加请求头" },
      { name: "-d", description: "发送请求体" },
      { name: "--connect-timeout", description: "连接超时秒数" },
    ],
  },
  {
    name: "nginx",
    description: "Nginx 服务管理",
    flags: [
      { name: "-t", description: "测试配置文件语法" },
      { name: "-T", description: "测试并输出完整合并配置" },
      { name: "-s", description: "发送控制信号", values: ["reload", "stop", "quit", "reopen"] },
      { name: "-V", description: "查看版本与编译参数" },
    ],
  },
  {
    name: "tmux",
    description: "终端复用器",
    subcommands: [
      { name: "ls", description: "列出会话" },
      { name: "attach", description: "恢复已有会话", flags: [{ name: "-t", description: "目标会话名" }] },
      { name: "new", description: "新建会话", flags: [{ name: "-s", description: "会话名称" }] },
      { name: "kill-session", description: "结束会话", flags: [{ name: "-t", description: "目标会话名" }] },
    ],
  },
  {
    name: "rsync",
    description: "增量文件同步",
    expectsPath: true,
    flags: [
      { name: "-avz", description: "归档模式 + 压缩传输" },
      { name: "-avzh", description: "归档压缩可读单位" },
      { name: "--progress", description: "显示传输进度" },
      { name: "--delete", description: "删除目标多余文件" },
      { name: "--dry-run", description: "仅预演不实际写入" },
    ],
  },
  {
    name: "scp",
    description: "SSH 安全拷贝",
    expectsPath: true,
    flags: [
      { name: "-r", description: "递归拷贝目录" },
      { name: "-P", description: "指定端口" },
      { name: "-i", description: "指定私钥文件" },
    ],
  },
];

/**
 * Parses and validates user-provided custom JSON command specs.
 */
export function parseCustomCommandSpecs(rawJson: string): CommandSpec[] {
  const trimmed = rawJson.trim();
  if (!trimmed) {
    return [];
  }
  const parsed: unknown = JSON.parse(trimmed);
  if (!Array.isArray(parsed)) {
    throw new Error("自定义规则必须是 JSON 数组");
  }
  const validated: CommandSpec[] = [];
  for (const item of parsed) {
    if (!item || typeof item !== "object" || typeof (item as CommandSpec).name !== "string") {
      throw new Error("每条自定义规则必须包含字符串字段 `name`");
    }
    const spec = item as CommandSpec;
    validated.push({
      name: spec.name.trim(),
      description: typeof spec.description === "string" ? spec.description : "自定义命令",
      subcommands: Array.isArray(spec.subcommands) ? spec.subcommands : undefined,
      flags: Array.isArray(spec.flags) ? spec.flags : undefined,
      expectsPath: Boolean(spec.expectsPath),
    });
  }
  return validated;
}

/**
 * Matches the active cursor token against built-in + custom declarative specs,
 * supporting nested subcommands (e.g. `docker compose up`) and option value enums.
 */
export function getRuleCandidates(
  draft: string,
  cursor: number,
  customSpecs: CommandSpec[] = [],
): CompletionCandidate[] {
  const specs =
    customSpecs.length > 0
      ? [...customSpecs, ...BUILTIN_COMMAND_SPECS]
      : BUILTIN_COMMAND_SPECS;

  const ctx = extractCursorContext(draft, cursor);
  const prefix = ctx.currentPrefix;
  const prefixLower = prefix.toLowerCase();

  if (ctx.activeCommandIndex === 0) {
    const matched = specs.filter((s) =>
      prefixLower ? s.name.toLowerCase().startsWith(prefixLower) : true,
    );
    return matched.slice(0, 10).map((s) => ({
      value: s.name,
      label: s.name,
      kind: "command",
      description: s.description,
    }));
  }

  const head = ctx.commandTokens[0];
  const rootSpec = specs.find((s) => s.name === head);
  if (!rootSpec) {
    return [];
  }

  // Walk down nested subcommands before the active token
  let activeNode: { subcommands?: SubcommandSpec[]; flags?: FlagSpec[] } = rootSpec;
  const inheritedFlags: FlagSpec[] = [...(rootSpec.flags ?? [])];
  let nonFlagDepth = 0;

  for (let i = 1; i < ctx.activeCommandIndex; i += 1) {
    const tok = ctx.commandTokens[i];
    if (!tok || tok.startsWith("-")) {
      continue;
    }
    const nextSub = activeNode.subcommands?.find((s) => s.name === tok);
    if (nextSub) {
      activeNode = nextSub;
      if (nextSub.flags) {
        inheritedFlags.push(...nextSub.flags);
      }
      nonFlagDepth = 0;
    } else {
      nonFlagDepth += 1;
    }
  }

  // Check if previous token is a flag with enumerated values (e.g. `nginx -s `, `kubectl -o `)
  const prevToken =
    ctx.activeCommandIndex > 1 ? ctx.commandTokens[ctx.activeCommandIndex - 1] : "";
  if (prevToken.startsWith("-")) {
    const flagWithVals = inheritedFlags.find(
      (f) => f.name === prevToken && f.values && f.values.length > 0,
    );
    if (flagWithVals?.values) {
      return flagWithVals.values
        .filter((v) => v.toLowerCase().startsWith(prefixLower))
        .map((v) => ({
          value: v,
          label: v,
          kind: "subcommand",
          description: `${flagWithVals.name} 可选值`,
        }));
    }
  }

  const results: CompletionCandidate[] = [];

  if (nonFlagDepth === 0 && activeNode.subcommands && !prefix.startsWith("-")) {
    for (const sub of activeNode.subcommands) {
      if (sub.name.toLowerCase().startsWith(prefixLower)) {
        results.push({
          value: sub.name,
          label: sub.name,
          kind: "subcommand",
          description: sub.description,
        });
      }
    }
  }

  if (prefix.startsWith("-") || results.length === 0) {
    const seen = new Set<string>();
    for (const flag of inheritedFlags) {
      if (seen.has(flag.name)) {
        continue;
      }
      if (flag.name.toLowerCase().startsWith(prefixLower)) {
        seen.add(flag.name);
        results.push({
          value: flag.name,
          label: flag.name,
          kind: "flag",
          description: flag.description,
        });
      }
    }
  }

  return results.slice(0, 12);
}
