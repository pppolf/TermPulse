import { invoke } from "@tauri-apps/api/core";
import type {
  ActivePortForwardInfo,
  PortForwardKind,
  PortForwardRule,
  ProxyConfig,
  StartPortForwardSpec,
} from "@/types/host";

export function parseProxyConfig(raw: string | null | undefined): ProxyConfig | null {
  if (!raw || !raw.trim()) {
    return null;
  }
  try {
    const parsed = JSON.parse(raw) as Partial<ProxyConfig>;
    if (
      (parsed.kind !== "socks5" && parsed.kind !== "http") ||
      typeof parsed.host !== "string" ||
      !parsed.host.trim() ||
      typeof parsed.port !== "number" ||
      !Number.isInteger(parsed.port) ||
      parsed.port < 1 ||
      parsed.port > 65535
    ) {
      return null;
    }
    return {
      kind: parsed.kind,
      host: parsed.host.trim(),
      port: parsed.port,
      username: typeof parsed.username === "string" && parsed.username.trim()
        ? parsed.username.trim()
        : null,
      hasPassword: Boolean(parsed.hasPassword),
    };
  } catch {
    return null;
  }
}

export async function portForwardRuleList(hostId: string): Promise<PortForwardRule[]> {
  return invoke<PortForwardRule[]>("port_forward_rule_list", { hostId });
}

export async function portForwardRuleUpsert(request: {
  id?: string | null;
  hostId: string;
  name: string;
  kind: PortForwardKind;
  bindHost?: string;
  bindPort: number;
  targetHost?: string;
  targetPort?: number;
  autoStart?: boolean;
}): Promise<PortForwardRule> {
  return invoke<PortForwardRule>("port_forward_rule_upsert", { request });
}

export async function portForwardRuleDelete(id: string): Promise<void> {
  await invoke("port_forward_rule_delete", { id });
}

export async function portForwardListActive(
  sessionId: string,
): Promise<ActivePortForwardInfo[]> {
  return invoke<ActivePortForwardInfo[]>("port_forward_list_active", { sessionId });
}

export async function portForwardStart(
  sessionId: string,
  spec: StartPortForwardSpec,
): Promise<ActivePortForwardInfo> {
  return invoke<ActivePortForwardInfo>("port_forward_start", { sessionId, spec });
}

export async function portForwardStop(
  sessionId: string,
  forwardId: string,
): Promise<boolean> {
  return invoke<boolean>("port_forward_stop", { sessionId, forwardId });
}

export function getPortForwardErrorHint(
  errorMessage: string,
  kind?: PortForwardKind,
): string | null {
  const lower = errorMessage.toLowerCase();
  if (
    lower.includes("remote server rejected port forward") ||
    lower.includes("request was rejected by the other party")
  ) {
    return "远端端口可能已被占用，或服务端 sshd 禁用了远程转发（AllowTcpForwarding / PermitListen）。若想在本机访问远端端口，请改用「本地转发 (-L)」。";
  }
  if (
    lower.includes("failed to bind local port") ||
    lower.includes("failed to bind socks5 listener")
  ) {
    return "本机监听端口已被其他进程占用，或无权限绑定该地址；可更换本机端口，或填 0 自动分配可用端口。";
  }
  if (
    lower.includes("administratively prohibited") ||
    lower.includes("administrativelyprohibited")
  ) {
    if (kind === "remote") {
      return "远端 SSH 服务端策略拒绝了远程转发，请检查 sshd 的 AllowTcpForwarding / PermitListen 配置。";
    }
    return "远端 SSH 服务端策略拒绝了该转发目标，请检查 sshd 的 AllowTcpForwarding 与 PermitOpen 白名单（注意 127.0.0.1 与 localhost 区分）。";
  }
  if (lower.includes("connectfailed") || lower.includes("connect failed")) {
    return "远端 SSH 服务端无法连到目标地址与端口，请确认远端目标服务已启动且监听在对应地址上。";
  }
  return null;
}
