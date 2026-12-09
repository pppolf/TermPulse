import { invoke } from "@tauri-apps/api/core";
import { t } from "@/i18n";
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
    return t("forwards.hint.remoteRejected");
  }
  if (
    lower.includes("failed to bind local port") ||
    lower.includes("failed to bind socks5 listener")
  ) {
    return t("forwards.hint.localBindFailed");
  }
  if (
    lower.includes("administratively prohibited") ||
    lower.includes("administrativelyprohibited")
  ) {
    if (kind === "remote") {
      return t("forwards.hint.adminProhibitedRemote");
    }
    return t("forwards.hint.adminProhibitedTarget");
  }
  if (lower.includes("connectfailed") || lower.includes("connect failed")) {
    return t("forwards.hint.connectFailed");
  }
  return null;
}
