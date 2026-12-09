import { activeLocale, t } from "@/i18n";
import { extractCursorContext, type CompletionCandidate } from "../draft";

export interface FlagSpec {
  name: string;
  description: string;
  descriptionZh?: string;
  values?: string[];
}

export interface SubcommandSpec {
  name: string;
  description: string;
  descriptionZh?: string;
  subcommands?: SubcommandSpec[];
  flags?: FlagSpec[];
  expectsPath?: boolean;
}

export interface CommandSpec {
  name: string;
  description: string;
  descriptionZh?: string;
  subcommands?: SubcommandSpec[];
  flags?: FlagSpec[];
  expectsPath?: boolean;
}

function localizedSpecDescription(item: {
  description: string;
  descriptionZh?: string;
}): string {
  return activeLocale.value === "zh-CN" && item.descriptionZh
    ? item.descriptionZh
    : item.description;
}

export const BUILTIN_COMMAND_SPECS: CommandSpec[] = [
  {
    name: "git",
    description: "Distributed version control",
    descriptionZh: "分布式版本控制",
    subcommands: [
      {
        name: "status",
        description: "Show working tree status",
        descriptionZh: "查看工作区状态",
        flags: [
          { name: "--short", description: "Short status output", descriptionZh: "精简状态输出" },
          { name: "--branch", description: "Show branch information", descriptionZh: "显示分支信息" },
          { name: "-sb", description: "Short status with branch", descriptionZh: "精简输出含分支" },
        ],
      },
      {
        name: "stash",
        description: "Stash local changes",
        descriptionZh: "暂存本地改动",
        subcommands: [
          { name: "push", description: "Stash current changes", descriptionZh: "暂存当前更改" },
          { name: "pop", description: "Apply and drop latest stash", descriptionZh: "恢复并移除最新暂存" },
          { name: "list", description: "List stashed entries", descriptionZh: "查看暂存列表" },
          { name: "apply", description: "Apply stash without dropping", descriptionZh: "应用暂存但不删除" },
          { name: "drop", description: "Drop a stash entry", descriptionZh: "删除暂存项" },
        ],
      },
      {
        name: "switch",
        description: "Switch branches",
        descriptionZh: "切换分支",
        flags: [{ name: "-c", description: "Create and switch to branch", descriptionZh: "创建并切换分支" }],
      },
      {
        name: "checkout",
        description: "Switch branches or restore files",
        descriptionZh: "检出分支或文件",
        flags: [{ name: "-b", description: "Create and checkout branch", descriptionZh: "创建并检出分支" }],
      },
      {
        name: "add",
        description: "Stage files for commit",
        descriptionZh: "添加文件到暂存区",
        flags: [
          { name: "-A", description: "Stage all changes", descriptionZh: "添加全部改动" },
          { name: "-p", description: "Interactively stage hunks", descriptionZh: "交互式分块暂存" },
        ],
        expectsPath: true,
      },
      {
        name: "commit",
        description: "Record staged changes",
        descriptionZh: "提交暂存改动",
        flags: [
          { name: "-m", description: "Commit message", descriptionZh: "提交说明" },
          { name: "--amend", description: "Amend previous commit", descriptionZh: "修改最近一次提交" },
          { name: "-am", description: "Stage and commit tracked files", descriptionZh: "暂存并提交已跟踪文件" },
        ],
      },
      {
        name: "diff",
        description: "Show changes",
        descriptionZh: "查看差异",
        flags: [
          { name: "--staged", description: "Show staged changes", descriptionZh: "查看暂存区差异" },
          { name: "--stat", description: "Show diffstat summary", descriptionZh: "仅显示统计" },
        ],
      },
      {
        name: "log",
        description: "Show commit logs",
        descriptionZh: "查看提交日志",
        flags: [
          { name: "--oneline", description: "One line per commit", descriptionZh: "单行输出" },
          { name: "--graph", description: "Draw commit graph", descriptionZh: "绘制分支图" },
          { name: "-n", description: "Limit commit count", descriptionZh: "限制条数" },
          { name: "--stat", description: "Show changed files", descriptionZh: "显示变更文件" },
        ],
      },
      {
        name: "pull",
        description: "Fetch and integrate remote branch",
        descriptionZh: "拉取远端分支",
        flags: [{ name: "--rebase", description: "Rebase instead of merge", descriptionZh: "以变基方式合并" }],
      },
      {
        name: "push",
        description: "Push local commits",
        descriptionZh: "推送本地提交",
        flags: [
          { name: "-u", description: "Set upstream tracking branch", descriptionZh: "绑定上游分支" },
          { name: "--force-with-lease", description: "Safer force push", descriptionZh: "安全强推" },
        ],
      },
      {
        name: "fetch",
        description: "Fetch remote refs",
        descriptionZh: "拉取远端引用",
        flags: [
          { name: "--all", description: "Fetch all remotes", descriptionZh: "拉取所有远端" },
          { name: "--prune", description: "Prune deleted remote branches", descriptionZh: "清理已删除远端分支" },
        ],
      },
      {
        name: "branch",
        description: "Manage branches",
        descriptionZh: "管理分支",
        flags: [
          { name: "-a", description: "List local and remote branches", descriptionZh: "查看全部本地与远端分支" },
          { name: "-d", description: "Delete merged branch", descriptionZh: "删除已合并分支" },
          { name: "-vv", description: "Show upstream and latest commit", descriptionZh: "显示上游与最新提交" },
        ],
      },
      {
        name: "rebase",
        description: "Rebase branch",
        descriptionZh: "变基分支",
        flags: [
          { name: "--continue", description: "Continue rebase", descriptionZh: "继续变基" },
          { name: "--abort", description: "Abort rebase", descriptionZh: "中止变基" },
        ],
      },
      {
        name: "merge",
        description: "Merge branch",
        descriptionZh: "合并分支",
        flags: [
          { name: "--no-ff", description: "Disable fast-forward merge", descriptionZh: "禁用快进合并" },
          { name: "--abort", description: "Abort merge", descriptionZh: "中止合并" },
        ],
      },
      {
        name: "reset",
        description: "Reset current HEAD",
        descriptionZh: "重置指针",
        flags: [
          { name: "--soft", description: "Keep index and working tree", descriptionZh: "保留暂存区和工作区" },
          { name: "--hard", description: "Discard working tree changes", descriptionZh: "丢弃工作区改动" },
        ],
      },
      {
        name: "remote",
        description: "Manage remote repositories",
        descriptionZh: "管理远端仓库",
        flags: [{ name: "-v", description: "Show remote URLs", descriptionZh: "查看远端地址" }],
      },
      {
        name: "tag",
        description: "Manage tags",
        descriptionZh: "管理标签",
        flags: [{ name: "-l", description: "List tags", descriptionZh: "列出标签" }],
      },
    ],
    flags: [
      { name: "--short", description: "Short output", descriptionZh: "精简输出" },
      { name: "--oneline", description: "Single-line format", descriptionZh: "单行格式" },
      { name: "--stat", description: "Show diff statistics", descriptionZh: "显示变更统计" },
    ],
  },
  {
    name: "ls",
    description: "List directory contents",
    descriptionZh: "列出目录内容",
    expectsPath: true,
    flags: [
      { name: "-la", description: "Long format with hidden files", descriptionZh: "长格式含隐藏文件" },
      { name: "-lh", description: "Human-readable file sizes", descriptionZh: "可读文件大小" },
      { name: "-ltr", description: "Sort by modification time (oldest first)", descriptionZh: "按修改时间倒序" },
      { name: "-R", description: "List subdirectories recursively", descriptionZh: "递归列出子目录" },
    ],
  },
  {
    name: "cd",
    description: "Change working directory",
    descriptionZh: "切换工作目录",
    expectsPath: true,
  },
  {
    name: "cat",
    description: "Display file contents",
    descriptionZh: "查看文件内容",
    expectsPath: true,
    flags: [
      { name: "-n", description: "Number output lines", descriptionZh: "显示行号" },
      { name: "-A", description: "Show non-printing characters", descriptionZh: "显示不可见字符" },
    ],
  },
  {
    name: "grep",
    description: "Search text patterns",
    descriptionZh: "文本搜索",
    expectsPath: true,
    flags: [
      { name: "-rn", description: "Recursive search with line numbers", descriptionZh: "递归搜索并显示行号" },
      { name: "-i", description: "Ignore case", descriptionZh: "忽略大小写" },
      { name: "-E", description: "Extended regular expressions", descriptionZh: "扩展正则表达式" },
      { name: "-v", description: "Invert match", descriptionZh: "反向匹配" },
      { name: "-C", description: "Show context lines", descriptionZh: "显示上下文行数" },
      { name: "--color=auto", description: "Highlight matches", descriptionZh: "高亮匹配词" },
    ],
  },
  {
    name: "find",
    description: "Search for files and directories",
    descriptionZh: "查找文件与目录",
    expectsPath: true,
    flags: [
      { name: "-name", description: "Match by filename", descriptionZh: "按文件名匹配" },
      { name: "-iname", description: "Case-insensitive filename match", descriptionZh: "忽略大小写按名匹配" },
      { name: "-type", description: "Match by type (f/d/l)", descriptionZh: "按类型(f/d/l)匹配", values: ["f", "d", "l"] },
      { name: "-maxdepth", description: "Maximum recursion depth", descriptionZh: "最大递归深度" },
      { name: "-mtime", description: "Filter by modified days", descriptionZh: "按修改天数筛选" },
      { name: "-size", description: "Filter by file size", descriptionZh: "按大小筛选" },
    ],
  },
  {
    name: "tail",
    description: "Output end of files",
    descriptionZh: "查看文件末尾",
    expectsPath: true,
    flags: [
      { name: "-f", description: "Follow appended output", descriptionZh: "持续追踪日志新增" },
      { name: "-F", description: "Follow with log rotation", descriptionZh: "追踪含日志轮转" },
      { name: "-n", description: "Number of lines to show", descriptionZh: "指定显示行数" },
    ],
  },
  {
    name: "head",
    description: "Output start of files",
    descriptionZh: "查看文件开头",
    expectsPath: true,
    flags: [
      { name: "-n", description: "Number of lines to show", descriptionZh: "指定显示行数" },
      { name: "-c", description: "Number of bytes to show", descriptionZh: "指定显示字节数" },
    ],
  },
  {
    name: "systemctl",
    description: "Manage systemd services",
    descriptionZh: "systemd 服务管理",
    subcommands: [
      { name: "status", description: "Show service status", descriptionZh: "查看服务运行状态" },
      { name: "start", description: "Start service", descriptionZh: "启动服务" },
      { name: "stop", description: "Stop service", descriptionZh: "停止服务" },
      { name: "restart", description: "Restart service", descriptionZh: "重启服务" },
      { name: "reload", description: "Reload configuration", descriptionZh: "热重载配置" },
      { name: "enable", description: "Enable on boot", descriptionZh: "设置开机自启" },
      { name: "disable", description: "Disable on boot", descriptionZh: "取消开机自启" },
      { name: "daemon-reload", description: "Reload unit files", descriptionZh: "重载 unit 配置" },
      { name: "list-units", description: "List loaded units", descriptionZh: "列出已加载单元" },
      { name: "is-active", description: "Check if service is active", descriptionZh: "检查服务是否活跃" },
    ],
    flags: [
      { name: "--no-pager", description: "Disable pager output", descriptionZh: "禁用分页直接输出" },
      { name: "--user", description: "User systemd instance", descriptionZh: "用户级 systemd" },
      { name: "--type=service", description: "Filter service units only", descriptionZh: "仅筛选 service 单元" },
    ],
  },
  {
    name: "journalctl",
    description: "Query systemd journal logs",
    descriptionZh: "查看 systemd 日志",
    flags: [
      { name: "-u", description: "Filter by unit name", descriptionZh: "按 unit 服务名过滤" },
      { name: "-f", description: "Follow new log entries", descriptionZh: "持续追踪新日志" },
      { name: "-n", description: "Show recent N lines", descriptionZh: "显示最近 N 行" },
      { name: "-xe", description: "Jump to end with explanations", descriptionZh: "跳至末尾并附带说明" },
      { name: "--since", description: 'Start time (e.g. "1 hour ago")', descriptionZh: '起始时间（如 "1 hour ago"）' },
      { name: "--no-pager", description: "Disable pager", descriptionZh: "不启用分页" },
    ],
  },
  {
    name: "docker",
    description: "Docker container management",
    descriptionZh: "Docker 容器管理",
    subcommands: [
      {
        name: "ps",
        description: "List containers",
        descriptionZh: "列出容器",
        flags: [
          { name: "-a", description: "Include stopped containers", descriptionZh: "含已停止容器" },
          { name: "--format", description: "Custom output format", descriptionZh: "自定义输出格式" },
        ],
      },
      {
        name: "logs",
        description: "View container logs",
        descriptionZh: "查看容器日志",
        flags: [
          { name: "-f", description: "Follow log output", descriptionZh: "持续追踪" },
          { name: "--tail", description: "Last N lines", descriptionZh: "最后 N 行" },
          { name: "-t", description: "Show timestamps", descriptionZh: "显示时间戳" },
        ],
      },
      {
        name: "exec",
        description: "Run command in container",
        descriptionZh: "进入容器执行命令",
        flags: [
          { name: "-it", description: "Interactive TTY", descriptionZh: "交互式终端" },
          { name: "-u", description: "Specify user", descriptionZh: "指定用户" },
        ],
      },
      {
        name: "compose",
        description: "Docker Compose orchestration",
        descriptionZh: "Docker Compose 编排",
        subcommands: [
          {
            name: "up",
            description: "Start service stack",
            descriptionZh: "启动服务栈",
            flags: [
              { name: "-d", description: "Run in detached mode", descriptionZh: "后台运行" },
              { name: "--build", description: "Rebuild images", descriptionZh: "重建镜像" },
            ],
          },
          {
            name: "down",
            description: "Stop and remove stack",
            descriptionZh: "停止并清理服务栈",
            flags: [{ name: "-v", description: "Remove named volumes", descriptionZh: "同时删除卷" }],
          },
          { name: "ps", description: "Show compose container status", descriptionZh: "查看编排容器状态" },
          {
            name: "logs",
            description: "View service logs",
            descriptionZh: "查看服务日志",
            flags: [
              { name: "-f", description: "Follow logs", descriptionZh: "追踪日志" },
              { name: "--tail", description: "Tail line count", descriptionZh: "尾部行数" },
            ],
          },
          { name: "restart", description: "Restart services", descriptionZh: "重启服务" },
          { name: "pull", description: "Pull latest images", descriptionZh: "拉取最新镜像" },
          { name: "build", description: "Build service images", descriptionZh: "构建服务镜像" },
        ],
        flags: [{ name: "-f", description: "Specify compose file", descriptionZh: "指定 compose 文件" }],
      },
      { name: "images", description: "List local images", descriptionZh: "列出本地镜像" },
      { name: "restart", description: "Restart container", descriptionZh: "重启容器" },
      { name: "stop", description: "Stop container", descriptionZh: "停止容器" },
      {
        name: "rm",
        description: "Remove container",
        descriptionZh: "删除容器",
        flags: [{ name: "-f", description: "Force removal", descriptionZh: "强制删除" }],
      },
      { name: "inspect", description: "Inspect object details", descriptionZh: "查看对象详情" },
      {
        name: "stats",
        description: "Live resource stats",
        descriptionZh: "实时资源监控",
        flags: [{ name: "--no-stream", description: "Sample once only", descriptionZh: "仅采集一次" }],
      },
      {
        name: "system",
        description: "System cleanup and usage",
        descriptionZh: "系统清理与状态",
        subcommands: [
          { name: "df", description: "Show disk usage", descriptionZh: "查看磁盘占用" },
          { name: "prune", description: "Remove unused resources", descriptionZh: "清理未用资源" },
        ],
      },
    ],
  },
  {
    name: "kubectl",
    description: "Kubernetes cluster management",
    descriptionZh: "Kubernetes 集群管理",
    subcommands: [
      {
        name: "get",
        description: "List resources",
        descriptionZh: "查看资源列表",
        subcommands: [
          { name: "pods", description: "List Pods", descriptionZh: "Pod 列表" },
          { name: "svc", description: "List Services", descriptionZh: "Service 列表" },
          { name: "deploy", description: "List Deployments", descriptionZh: "Deployment 列表" },
          { name: "nodes", description: "List Nodes", descriptionZh: "节点列表" },
          { name: "events", description: "Cluster events", descriptionZh: "集群事件" },
        ],
      },
      { name: "describe", description: "Show resource details", descriptionZh: "查看资源详情" },
      {
        name: "logs",
        description: "View Pod logs",
        descriptionZh: "查看 Pod 日志",
        flags: [
          { name: "-f", description: "Follow logs", descriptionZh: "持续追踪" },
          { name: "--tail=100", description: "Last 100 lines", descriptionZh: "尾部 100 行" },
          { name: "-c", description: "Specify container", descriptionZh: "指定容器" },
        ],
      },
      {
        name: "exec",
        description: "Execute command in container",
        descriptionZh: "在容器中执行命令",
        flags: [{ name: "-it", description: "Interactive TTY", descriptionZh: "交互式终端" }],
      },
      {
        name: "apply",
        description: "Apply manifest",
        descriptionZh: "应用配置清单",
        flags: [{ name: "-f", description: "Specify YAML file", descriptionZh: "指定 YAML 文件" }],
        expectsPath: true,
      },
      { name: "delete", description: "Delete resources", descriptionZh: "删除资源" },
      {
        name: "rollout",
        description: "Manage rollouts",
        descriptionZh: "滚动发布管理",
        subcommands: [
          { name: "status", description: "Watch rollout progress", descriptionZh: "查看发布进度" },
          { name: "restart", description: "Trigger rolling restart", descriptionZh: "触发滚动重启" },
          { name: "undo", description: "Rollback to previous revision", descriptionZh: "回滚上一版" },
        ],
      },
      {
        name: "top",
        description: "Display resource usage",
        descriptionZh: "查看资源使用",
        subcommands: [
          { name: "pods", description: "Pod CPU / memory", descriptionZh: "Pod CPU/内存" },
          { name: "nodes", description: "Node CPU / memory", descriptionZh: "节点 CPU/内存" },
        ],
      },
    ],
    flags: [
      { name: "-n", description: "Target namespace", descriptionZh: "指定命名空间" },
      { name: "-A", description: "All namespaces", descriptionZh: "所有命名空间" },
      { name: "-o", description: "Output format", descriptionZh: "输出格式", values: ["wide", "yaml", "json"] },
    ],
  },
  {
    name: "tar",
    description: "Archive and compress files",
    descriptionZh: "归档与压缩",
    expectsPath: true,
    flags: [
      { name: "-czvf", description: "Create gzip archive", descriptionZh: "打包并 gzip 压缩" },
      { name: "-xzvf", description: "Extract .tar.gz archive", descriptionZh: "解压 .tar.gz" },
      { name: "-tzvf", description: "List archive contents", descriptionZh: "列出归档内容" },
      { name: "-C", description: "Target extraction directory", descriptionZh: "指定解压目录" },
    ],
  },
  {
    name: "chmod",
    description: "Change file permissions",
    descriptionZh: "修改文件权限",
    expectsPath: true,
    flags: [
      { name: "+x", description: "Add execute permission", descriptionZh: "添加可执行权限" },
      { name: "600", description: "Owner read/write only (recommended for keys)", descriptionZh: "仅所有者读写（私钥推荐）" },
      { name: "644", description: "Owner read/write, others read-only", descriptionZh: "所有者读写、其他只读" },
      { name: "755", description: "Standard directory/script permissions", descriptionZh: "标准目录/脚本权限" },
      { name: "-R", description: "Apply recursively", descriptionZh: "递归修改" },
    ],
  },
  {
    name: "chown",
    description: "Change file owner",
    descriptionZh: "修改文件所有者",
    expectsPath: true,
    flags: [{ name: "-R", description: "Apply recursively", descriptionZh: "递归修改" }],
  },
  {
    name: "ps",
    description: "Report process status",
    descriptionZh: "查看进程状态",
    flags: [
      { name: "aux", description: "Full details for all processes", descriptionZh: "查看所有进程完整信息" },
      { name: "-ef", description: "Standard full-format listing", descriptionZh: "标准全格式进程列表" },
      { name: "--sort=-%mem", description: "Sort by memory usage descending", descriptionZh: "按内存占用降序" },
      { name: "--sort=-%cpu", description: "Sort by CPU usage descending", descriptionZh: "按 CPU 占用降序" },
    ],
  },
  {
    name: "ss",
    description: "Inspect sockets and ports",
    descriptionZh: "查看网络连接与端口",
    flags: [
      { name: "-tulpn", description: "Listening TCP/UDP ports with processes", descriptionZh: "查看所有 TCP/UDP 监听端口及进程" },
      { name: "-antp", description: "All TCP connections", descriptionZh: "查看全部 TCP 连接" },
      { name: "-s", description: "Socket summary stats", descriptionZh: "连接摘要统计" },
    ],
  },
  {
    name: "curl",
    description: "HTTP request debugging",
    descriptionZh: "HTTP 请求调试",
    flags: [
      { name: "-I", description: "Fetch response headers only", descriptionZh: "仅获取响应头" },
      { name: "-L", description: "Follow redirects", descriptionZh: "跟随重定向" },
      { name: "-sS", description: "Silent mode while showing errors", descriptionZh: "静默模式但保留错误" },
      { name: "-v", description: "Verbose handshake and headers", descriptionZh: "详细握手与头信息" },
      { name: "-X", description: "HTTP method", descriptionZh: "指定 HTTP 方法", values: ["GET", "POST", "PUT", "DELETE"] },
      { name: "-H", description: "Add request header", descriptionZh: "添加请求头" },
      { name: "-d", description: "Send request body", descriptionZh: "发送请求体" },
      { name: "--connect-timeout", description: "Connection timeout in seconds", descriptionZh: "连接超时秒数" },
    ],
  },
  {
    name: "nginx",
    description: "Nginx web server control",
    descriptionZh: "Nginx 服务管理",
    flags: [
      { name: "-t", description: "Test configuration syntax", descriptionZh: "测试配置文件语法" },
      { name: "-T", description: "Test and dump full configuration", descriptionZh: "测试并输出完整合并配置" },
      { name: "-s", description: "Send control signal", descriptionZh: "发送控制信号", values: ["reload", "stop", "quit", "reopen"] },
      { name: "-V", description: "Show version and build flags", descriptionZh: "查看版本与编译参数" },
    ],
  },
  {
    name: "tmux",
    description: "Terminal multiplexer",
    descriptionZh: "终端复用器",
    subcommands: [
      { name: "ls", description: "List sessions", descriptionZh: "列出会话" },
      {
        name: "attach",
        description: "Attach to existing session",
        descriptionZh: "恢复已有会话",
        flags: [{ name: "-t", description: "Target session name", descriptionZh: "目标会话名" }],
      },
      {
        name: "new",
        description: "Create new session",
        descriptionZh: "新建会话",
        flags: [{ name: "-s", description: "Session name", descriptionZh: "会话名称" }],
      },
      {
        name: "kill-session",
        description: "Kill session",
        descriptionZh: "结束会话",
        flags: [{ name: "-t", description: "Target session name", descriptionZh: "目标会话名" }],
      },
    ],
  },
  {
    name: "rsync",
    description: "Incremental file sync",
    descriptionZh: "增量文件同步",
    expectsPath: true,
    flags: [
      { name: "-avz", description: "Archive mode with compression", descriptionZh: "归档模式 + 压缩传输" },
      { name: "-avzh", description: "Archive, compressed, human-readable", descriptionZh: "归档压缩可读单位" },
      { name: "--progress", description: "Show transfer progress", descriptionZh: "显示传输进度" },
      { name: "--delete", description: "Delete extraneous target files", descriptionZh: "删除目标多余文件" },
      { name: "--dry-run", description: "Simulate without writing", descriptionZh: "仅预演不实际写入" },
    ],
  },
  {
    name: "scp",
    description: "Secure file copy over SSH",
    descriptionZh: "SSH 安全拷贝",
    expectsPath: true,
    flags: [
      { name: "-r", description: "Copy directories recursively", descriptionZh: "递归拷贝目录" },
      { name: "-P", description: "Specify SSH port", descriptionZh: "指定端口" },
      { name: "-i", description: "Identity private key file", descriptionZh: "指定私钥文件" },
    ],
  },
  {
    name: "pm2",
    description: "Node.js process manager",
    descriptionZh: "Node.js 进程守护管理",
    subcommands: [
      { name: "list", description: "List all managed processes", descriptionZh: "查看全部进程列表" },
      {
        name: "logs",
        description: "Stream live logs",
        descriptionZh: "查看实时日志",
        flags: [
          { name: "--lines", description: "Number of lines", descriptionZh: "显示行数" },
          { name: "--err", description: "Error logs only", descriptionZh: "仅错误日志" },
        ],
      },
      { name: "restart", description: "Restart application", descriptionZh: "重启应用" },
      { name: "reload", description: "Zero-downtime reload", descriptionZh: "零停机重载应用" },
      { name: "stop", description: "Stop application", descriptionZh: "停止应用" },
      { name: "delete", description: "Remove application", descriptionZh: "移除应用" },
      { name: "start", description: "Start script or ecosystem file", descriptionZh: "启动脚本或配置", expectsPath: true },
      { name: "monit", description: "Live CPU/memory dashboard", descriptionZh: "实时 CPU/内存监控面板" },
      { name: "save", description: "Save current process list", descriptionZh: "保存当前进程快照" },
    ],
  },
  {
    name: "supervisorctl",
    description: "Supervisor process control",
    descriptionZh: "Supervisor 后台进程管理",
    subcommands: [
      { name: "status", description: "Show managed process status", descriptionZh: "查看全部受管进程状态" },
      { name: "restart", description: "Restart process", descriptionZh: "重启指定进程" },
      { name: "start", description: "Start process", descriptionZh: "启动指定进程" },
      { name: "stop", description: "Stop process", descriptionZh: "停止指定进程" },
      { name: "reread", description: "Reload config files", descriptionZh: "重新读取配置文件" },
      { name: "update", description: "Apply config changes", descriptionZh: "应用配置变更" },
      {
        name: "tail",
        description: "View process logs",
        descriptionZh: "查看进程输出日志",
        flags: [{ name: "-f", description: "Follow output", descriptionZh: "持续追踪" }],
      },
    ],
  },
  {
    name: "apt",
    description: "Debian / Ubuntu package manager",
    descriptionZh: "Debian / Ubuntu 软件包管理",
    subcommands: [
      { name: "update", description: "Refresh package index", descriptionZh: "刷新软件源索引" },
      {
        name: "upgrade",
        description: "Upgrade installed packages",
        descriptionZh: "升级已安装软件包",
        flags: [{ name: "-y", description: "Assume yes", descriptionZh: "自动确认" }],
      },
      {
        name: "install",
        description: "Install packages",
        descriptionZh: "安装软件包",
        flags: [{ name: "-y", description: "Assume yes", descriptionZh: "自动确认" }],
      },
      { name: "remove", description: "Remove packages", descriptionZh: "卸载软件包" },
      { name: "autoremove", description: "Remove unused dependencies", descriptionZh: "清理无用依赖" },
      { name: "search", description: "Search packages", descriptionZh: "搜索软件包" },
      {
        name: "list",
        description: "List packages",
        descriptionZh: "列出软件包",
        flags: [
          { name: "--installed", description: "Installed packages", descriptionZh: "已安装" },
          { name: "--upgradable", description: "Upgradable packages", descriptionZh: "可升级" },
        ],
      },
    ],
  },
  {
    name: "dnf",
    description: "RHEL / Rocky / Fedora package manager",
    descriptionZh: "RHEL / Rocky / Fedora 软件包管理",
    subcommands: [
      { name: "makecache", description: "Refresh metadata cache", descriptionZh: "刷新元数据缓存" },
      {
        name: "upgrade",
        description: "Upgrade packages",
        descriptionZh: "升级软件包",
        flags: [{ name: "-y", description: "Assume yes", descriptionZh: "自动确认" }],
      },
      {
        name: "install",
        description: "Install packages",
        descriptionZh: "安装软件包",
        flags: [{ name: "-y", description: "Assume yes", descriptionZh: "自动确认" }],
      },
      { name: "remove", description: "Remove packages", descriptionZh: "卸载软件包" },
      { name: "search", description: "Search packages", descriptionZh: "搜索软件包" },
      {
        name: "list",
        description: "List packages",
        descriptionZh: "列出软件包",
        flags: [{ name: "--installed", description: "Installed packages", descriptionZh: "已安装" }],
      },
    ],
  },
  {
    name: "ufw",
    description: "Uncomplicated Firewall (Ubuntu)",
    descriptionZh: "Ubuntu 简洁防火墙管理",
    subcommands: [
      {
        name: "status",
        description: "Show firewall status",
        descriptionZh: "查看防火墙状态",
        flags: [
          { name: "numbered", description: "Show rule numbers", descriptionZh: "带规则编号显示" },
          { name: "verbose", description: "Show verbose policy", descriptionZh: "显示详细策略" },
        ],
      },
      { name: "allow", description: "Allow port or service", descriptionZh: "放行端口或服务" },
      { name: "deny", description: "Deny port or source", descriptionZh: "拒绝端口或来源" },
      { name: "delete", description: "Delete by rule or number", descriptionZh: "按编号或规则删除" },
      { name: "enable", description: "Enable firewall", descriptionZh: "启用防火墙" },
      { name: "reload", description: "Reload firewall rules", descriptionZh: "重载防火墙规则" },
    ],
  },
  {
    name: "firewall-cmd",
    description: "Firewalld management",
    descriptionZh: "Firewalld 防火墙管理",
    flags: [
      { name: "--list-all", description: "List all rules in zone", descriptionZh: "列出当前区域全部规则" },
      { name: "--add-port=", description: "Open port (e.g. 443/tcp)", descriptionZh: "开放端口（如 443/tcp）" },
      { name: "--remove-port=", description: "Remove port", descriptionZh: "移除端口" },
      { name: "--permanent", description: "Persist rule across reloads", descriptionZh: "持久化规则" },
      { name: "--reload", description: "Reload firewall rules", descriptionZh: "重载生效" },
    ],
  },
  {
    name: "iptables",
    description: "Linux Netfilter firewall rules",
    descriptionZh: "Linux Netfilter 防火墙规则",
    flags: [
      { name: "-L", description: "List chains", descriptionZh: "列出规则链" },
      { name: "-n", description: "Numeric IP/port output", descriptionZh: "数字格式输出 IP/端口" },
      { name: "-v", description: "Show packet/byte counters", descriptionZh: "显示流量计数" },
      { name: "--line-numbers", description: "Show rule line numbers", descriptionZh: "显示规则行号" },
      { name: "-t", description: "Specify table", descriptionZh: "指定表名", values: ["filter", "nat", "mangle"] },
    ],
  },
  {
    name: "helm",
    description: "Kubernetes Helm package manager",
    descriptionZh: "Kubernetes Helm 包管理",
    subcommands: [
      {
        name: "list",
        description: "List releases",
        descriptionZh: "列出已发布 Release",
        flags: [{ name: "-A", description: "All namespaces", descriptionZh: "全部命名空间" }],
      },
      { name: "status", description: "Show release status", descriptionZh: "查看 Release 状态" },
      {
        name: "upgrade",
        description: "Upgrade or install release",
        descriptionZh: "升级或安装 Release",
        flags: [
          { name: "--install", description: "Install if not present", descriptionZh: "不存在时自动安装" },
          { name: "-f", description: "Specify values file", descriptionZh: "指定 values 文件" },
        ],
      },
      { name: "rollback", description: "Rollback to revision", descriptionZh: "回滚到指定版本" },
      { name: "uninstall", description: "Uninstall release", descriptionZh: "卸载 Release" },
      {
        name: "repo",
        description: "Repository management",
        descriptionZh: "仓库管理",
        subcommands: [
          { name: "update", description: "Update chart repositories", descriptionZh: "更新仓库索引" },
          { name: "list", description: "List repositories", descriptionZh: "列出仓库" },
        ],
      },
    ],
    flags: [{ name: "-n", description: "Target namespace", descriptionZh: "指定命名空间" }],
  },
  {
    name: "mysql",
    description: "MySQL / MariaDB client",
    descriptionZh: "MySQL / MariaDB 客户端",
    flags: [
      { name: "-h", description: "Database host", descriptionZh: "数据库主机" },
      { name: "-P", description: "Port number", descriptionZh: "端口号" },
      { name: "-u", description: "Username", descriptionZh: "用户名" },
      { name: "-p", description: "Prompt for password", descriptionZh: "交互式输入密码" },
      { name: "-e", description: "Execute SQL statement", descriptionZh: "直接执行 SQL 语句" },
    ],
  },
  {
    name: "psql",
    description: "PostgreSQL client",
    descriptionZh: "PostgreSQL 客户端",
    flags: [
      { name: "-h", description: "Database host", descriptionZh: "数据库主机" },
      { name: "-p", description: "Port number", descriptionZh: "端口号" },
      { name: "-U", description: "Username", descriptionZh: "用户名" },
      { name: "-d", description: "Target database", descriptionZh: "目标数据库" },
      { name: "-c", description: "Run single SQL command", descriptionZh: "执行单条 SQL 命令" },
    ],
  },
  {
    name: "redis-cli",
    description: "Redis CLI client",
    descriptionZh: "Redis 命令行客户端",
    flags: [
      { name: "-h", description: "Redis host", descriptionZh: "Redis 主机" },
      { name: "-p", description: "Port number", descriptionZh: "端口号" },
      { name: "-n", description: "Database number", descriptionZh: "数据库编号" },
      { name: "--stat", description: "Live stats sampling", descriptionZh: "实时状态采样" },
      { name: "--bigkeys", description: "Scan for big keys", descriptionZh: "扫描大 Key" },
      { name: "ping", description: "Check server connectivity", descriptionZh: "探测服务连通性" },
      { name: "info", description: "Show detailed server info", descriptionZh: "查看服务端详细指标" },
    ],
  },
  {
    name: "crontab",
    description: "Manage scheduled cron jobs",
    descriptionZh: "定时任务管理",
    flags: [
      { name: "-l", description: "List current cron jobs", descriptionZh: "列出当前定时任务" },
      { name: "-e", description: "Edit cron jobs", descriptionZh: "编辑定时任务" },
      { name: "-u", description: "Specify user", descriptionZh: "指定用户" },
    ],
  },
  {
    name: "certbot",
    description: "Let's Encrypt TLS certificates",
    descriptionZh: "Let's Encrypt TLS 证书管理",
    subcommands: [
      { name: "certificates", description: "List certificates and expiry", descriptionZh: "查看已签发证书及到期日" },
      {
        name: "renew",
        description: "Renew certificates",
        descriptionZh: "续期证书",
        flags: [{ name: "--dry-run", description: "Simulate renewal", descriptionZh: "模拟续期测试" }],
      },
      {
        name: "certonly",
        description: "Obtain certificate only",
        descriptionZh: "仅签发证书",
        flags: [
          { name: "--nginx", description: "Nginx plugin", descriptionZh: "Nginx 插件" },
          { name: "--webroot", description: "Webroot challenge", descriptionZh: "Webroot 验证" },
        ],
      },
    ],
  },
  {
    name: "screen",
    description: "GNU Screen terminal multiplexer",
    descriptionZh: "GNU Screen 终端复用器",
    flags: [
      { name: "-ls", description: "List sessions", descriptionZh: "列出已有会话" },
      { name: "-r", description: "Reattach session", descriptionZh: "恢复指定会话" },
      { name: "-S", description: "Create named session", descriptionZh: "新建命名会话" },
      { name: "-d", description: "Detach remote session", descriptionZh: "分离远程已附加会话" },
    ],
  },
  {
    name: "cargo",
    description: "Rust build and package manager",
    descriptionZh: "Rust 构建与包管理工具",
    subcommands: [
      {
        name: "build",
        description: "Compile project",
        descriptionZh: "编译项目",
        flags: [{ name: "--release", description: "Optimized release build", descriptionZh: "发布优化构建" }],
      },
      {
        name: "test",
        description: "Run tests",
        descriptionZh: "运行测试",
        flags: [
          { name: "--workspace", description: "Entire workspace", descriptionZh: "全工作区" },
          { name: "--nocapture", description: "Show stdout output", descriptionZh: "输出标准日志" },
        ],
      },
      { name: "check", description: "Fast type and borrow check", descriptionZh: "快速类型与借用检查" },
      { name: "clippy", description: "Static lint check", descriptionZh: "代码静态检查" },
      { name: "run", description: "Build and run", descriptionZh: "编译并运行" },
    ],
  },
  {
    name: "pnpm",
    description: "Fast Node.js package manager",
    descriptionZh: "高效 Node.js 包管理器",
    subcommands: [
      {
        name: "install",
        description: "Install dependencies",
        descriptionZh: "安装依赖",
        flags: [{ name: "--frozen-lockfile", description: "Strict lockfile install", descriptionZh: "严格按锁文件安装" }],
      },
      { name: "dev", description: "Start dev server", descriptionZh: "启动开发服务" },
      { name: "build", description: "Build for production", descriptionZh: "构建生产产物" },
      { name: "test", description: "Run tests", descriptionZh: "运行测试" },
      {
        name: "add",
        description: "Add dependency",
        descriptionZh: "添加依赖",
        flags: [{ name: "-D", description: "Dev dependency", descriptionZh: "开发依赖" }],
      },
    ],
  },
  {
    name: "python3",
    description: "Python 3 runtime",
    descriptionZh: "Python 3 运行时",
    expectsPath: true,
    flags: [
      { name: "-m", description: "Run library module", descriptionZh: "以模块方式运行", values: ["venv", "http.server", "pip", "pytest", "json.tool"] },
      { name: "-c", description: "Execute inline script", descriptionZh: "执行单行脚本" },
      { name: "--version", description: "Show version", descriptionZh: "查看版本" },
    ],
  },
  {
    name: "du",
    description: "Estimate directory disk usage",
    descriptionZh: "统计目录磁盘占用",
    expectsPath: true,
    flags: [
      { name: "-sh", description: "Summary in human-readable units", descriptionZh: "汇总并可读单位显示" },
      { name: "-h", description: "Human-readable sizes", descriptionZh: "可读单位" },
      { name: "--max-depth=1", description: "One directory level deep", descriptionZh: "仅展开一层子目录" },
    ],
  },
  {
    name: "lsof",
    description: "List open files and listening ports",
    descriptionZh: "查看打开文件与监听端口",
    flags: [
      { name: "-i", description: "Filter by port (e.g. -i :8080)", descriptionZh: "按网络端口过滤（如 -i :8080）" },
      { name: "-P", description: "Skip port name lookup", descriptionZh: "不解析端口服务名" },
      { name: "-n", description: "Skip hostname lookup", descriptionZh: "不解析主机名" },
      { name: "-p", description: "Filter by PID", descriptionZh: "按 PID 查看打开文件" },
    ],
  },
  {
    name: "ip",
    description: "Linux network configuration",
    descriptionZh: "现代 Linux 网络配置查看",
    subcommands: [
      { name: "addr", description: "Show interfaces and IP addresses", descriptionZh: "查看网卡与 IP 地址" },
      { name: "route", description: "Show routing table", descriptionZh: "查看路由表" },
      { name: "link", description: "Show network link status", descriptionZh: "查看网络接口链路状态" },
      { name: "neigh", description: "Show ARP neighbor table", descriptionZh: "查看 ARP 邻居表" },
    ],
    flags: [
      { name: "-c", description: "Colorized output", descriptionZh: "彩色高亮输出" },
      { name: "-br", description: "Brief tabular output", descriptionZh: "精简表格格式" },
    ],
  },
  {
    name: "dig",
    description: "DNS lookup diagnostics",
    descriptionZh: "DNS 解析诊断工具",
    flags: [
      { name: "+short", description: "Short answer only", descriptionZh: "仅返回精简解析结果" },
      { name: "+trace", description: "Trace full delegation path", descriptionZh: "追踪完整递归解析链路" },
      { name: "A", description: "IPv4 record", descriptionZh: "IPv4 记录" },
      { name: "AAAA", description: "IPv6 record", descriptionZh: "IPv6 记录" },
      { name: "TXT", description: "TXT record", descriptionZh: "TXT 记录" },
      { name: "MX", description: "Mail exchange record", descriptionZh: "邮件交换记录" },
    ],
  },
  {
    name: "df",
    description: "Report filesystem disk space",
    descriptionZh: "查看文件系统磁盘空间",
    flags: [
      { name: "-h", description: "Human-readable units", descriptionZh: "可读单位显示" },
      { name: "-T", description: "Show filesystem type", descriptionZh: "显示文件系统类型" },
      { name: "-i", description: "Show inode usage", descriptionZh: "查看 inode 使用率" },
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
    throw new Error(t("completion.spec.mustBeArray"));
  }
  const validated: CommandSpec[] = [];
  for (const item of parsed) {
    if (!item || typeof item !== "object" || typeof (item as CommandSpec).name !== "string") {
      throw new Error(t("completion.spec.missingName"));
    }
    const spec = item as CommandSpec;
    validated.push({
      name: spec.name.trim(),
      description:
        typeof spec.description === "string"
          ? spec.description
          : t("completion.spec.customCommand"),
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
      description: localizedSpecDescription(s),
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
          description: t("completion.spec.optionValue", { flag: flagWithVals.name }),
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
          description: localizedSpecDescription(sub),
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
          description: localizedSpecDescription(flag),
        });
      }
    }
  }

  return results.slice(0, 12);
}
