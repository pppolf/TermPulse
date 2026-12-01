import {
  extractCursorContext,
  type CompletionCandidate,
} from "./draft";

interface SimpleCommandSpec {
  name: string;
  description: string;
  subcommands?: Array<{ name: string; description: string }>;
  flags?: Array<{ name: string; description: string }>;
}

const PROTOTYPE_SPECS: SimpleCommandSpec[] = [
  {
    name: "git",
    description: "分布式版本控制",
    subcommands: [
      { name: "status", description: "查看工作区状态" },
      { name: "stash", description: "暂存本地改动" },
      { name: "switch", description: "切换分支" },
      { name: "checkout", description: "检出分支或文件" },
      { name: "commit", description: "提交暂存改动" },
      { name: "diff", description: "查看差异" },
      { name: "log", description: "查看提交日志" },
      { name: "pull", description: "拉取并合并远端分支" },
      { name: "push", description: "推送本地提交" },
      { name: "branch", description: "列出或管理分支" },
    ],
    flags: [
      { name: "--short", description: "精简输出" },
      { name: "--oneline", description: "单行日志格式" },
      { name: "--stat", description: "显示变更统计" },
    ],
  },
  {
    name: "ls",
    description: "列出目录内容",
    flags: [
      { name: "-la", description: "长格式含隐藏文件" },
      { name: "-lh", description: "可读文件大小" },
      { name: "-ltr", description: "按修改时间倒序" },
    ],
  },
  { name: "cd", description: "切换工作目录" },
  { name: "cat", description: "输出文件内容" },
  {
    name: "grep",
    description: "搜索文本内容",
    flags: [
      { name: "-rn", description: "递归并显示行号" },
      { name: "-i", description: "忽略大小写" },
      { name: "-E", description: "扩展正则" },
    ],
  },
  {
    name: "systemctl",
    description: "管理系统服务",
    subcommands: [
      { name: "status", description: "查看服务状态" },
      { name: "start", description: "启动服务" },
      { name: "stop", description: "停止服务" },
      { name: "restart", description: "重启服务" },
      { name: "reload", description: "热重载配置" },
      { name: "enable", description: "开机自启" },
    ],
  },
  {
    name: "docker",
    description: "容器管理工具",
    subcommands: [
      { name: "ps", description: "列出容器" },
      { name: "logs", description: "查看容器日志" },
      { name: "exec", description: "进入容器执行命令" },
      { name: "compose", description: "多容器编排" },
      { name: "images", description: "列出镜像" },
      { name: "restart", description: "重启容器" },
    ],
  },
  {
    name: "tail",
    description: "查看文件末尾",
    flags: [
      { name: "-f", description: "持续追踪输出" },
      { name: "-n", description: "指定显示行数" },
    ],
  },
];

export interface RemotePathQuery {
  dirPath: string;
  entryPrefix: string;
  /** Prefix prepended to matched entry name when constructing the replacement token */
  valuePrefix: string;
}

/**
 * Normalizes a POSIX path by resolving `.`, `..`, and duplicate slashes.
 */
export function normalizePosixPath(base: string, rel: string): string {
  const combined = rel.startsWith("/")
    ? rel
    : `${base.replace(/\/+$/, "") || ""}/${rel}`;
  const parts = combined.split("/");
  const stack: string[] = [];
  for (const part of parts) {
    if (!part || part === ".") {
      continue;
    }
    if (part === "..") {
      stack.pop();
    } else {
      stack.push(part);
    }
  }
  return `/${stack.join("/")}`;
}

/**
 * Parses an OSC 7 payload (`file://hostname/encoded/path`) emitted by remote shells
 * into a decoded POSIX directory path.
 */
export function parseOsc7Cwd(oscPayload: string): string | null {
  const trimmed = oscPayload.trim();
  if (!trimmed.startsWith("file://")) {
    return null;
  }
  const withoutScheme = trimmed.slice("file://".length);
  const slashIdx = withoutScheme.indexOf("/");
  if (slashIdx === -1) {
    return null;
  }
  const rawPath = withoutScheme.slice(slashIdx);
  let decoded: string;
  try {
    decoded = decodeURIComponent(rawPath);
  } catch {
    decoded = rawPath;
  }
  if (!decoded.startsWith("/")) {
    return null;
  }
  if (decoded.length > 1) {
    decoded = decoded.replace(/\/+$/, "");
  }
  return decoded || "/";
}

/**
 * Generates local rule candidates matching the active token at `cursor`.
 */
export function getLocalRuleCandidates(
  draft: string,
  cursor: number,
): CompletionCandidate[] {
  const ctx = extractCursorContext(draft, cursor);
  const prefix = ctx.currentPrefix;

  if (ctx.activeCommandIndex === 0) {
    if (!prefix) {
      return PROTOTYPE_SPECS.slice(0, 6).map((s) => ({
        value: s.name,
        label: s.name,
        kind: "command",
        description: s.description,
      }));
    }
    return PROTOTYPE_SPECS.filter((s) => s.name.startsWith(prefix)).map((s) => ({
      value: s.name,
      label: s.name,
      kind: "command",
      description: s.description,
    }));
  }

  const head = ctx.commandTokens[0];
  const spec = PROTOTYPE_SPECS.find((s) => s.name === head);
  if (!spec) {
    return [];
  }

  const results: CompletionCandidate[] = [];
  if (ctx.activeCommandIndex === 1 && spec.subcommands && !prefix.startsWith("-")) {
    for (const sub of spec.subcommands) {
      if (sub.name.startsWith(prefix)) {
        results.push({
          value: sub.name,
          label: sub.name,
          kind: "subcommand",
          description: sub.description,
        });
      }
    }
  }

  if (spec.flags && (prefix.startsWith("-") || results.length === 0)) {
    for (const flag of spec.flags) {
      if (flag.name.startsWith(prefix)) {
        results.push({
          value: flag.name,
          label: flag.name,
          kind: "flag",
          description: flag.description,
        });
      }
    }
  }

  return results;
}

/**
 * Detects whether the active token at `cursor` is an absolute remote path (`/srv/te`)
 * or a relative path (`./sub/fi`, `../bi`) when `remoteCwd` (from OSC 7) is known.
 */
export function parseRemotePathQuery(
  draft: string,
  cursor: number,
  remoteCwd?: string | null,
): RemotePathQuery | null {
  const ctx = extractCursorContext(draft, cursor);
  const prefix = ctx.currentPrefix;

  if (prefix.startsWith("/")) {
    const lastSlash = prefix.lastIndexOf("/");
    const dirPath = lastSlash === 0 ? "/" : prefix.slice(0, lastSlash);
    const entryPrefix = prefix.slice(lastSlash + 1);
    const valuePrefix = lastSlash === 0 ? "/" : `${dirPath}/`;
    return { dirPath, entryPrefix, valuePrefix };
  }

  if (
    remoteCwd &&
    remoteCwd.startsWith("/") &&
    (prefix.startsWith("./") || prefix.startsWith("../"))
  ) {
    const lastSlash = prefix.lastIndexOf("/");
    const relDir = prefix.slice(0, lastSlash + 1);
    const entryPrefix = prefix.slice(lastSlash + 1);
    const dirPath = normalizePosixPath(remoteCwd, relDir);
    return { dirPath, entryPrefix, valuePrefix: relDir };
  }

  return null;
}
