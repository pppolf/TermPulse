import { Channel, invoke } from "@tauri-apps/api/core";
import { quoteShellPath } from "@/completion/quoting";
import type {
  ConnectRequest,
  ConnectResponse,
  ErrorPayload,
  HostKeyDecision,
  ServerTelemetry,
  TerminalEvent,
  TmuxProbeResult,
} from "@/types/session";

const utf8Encoder = new TextEncoder();

export function encodeTerminalInput(text: string): number[] {
  return Array.from(utf8Encoder.encode(text));
}

export function parsePort(raw: string): number | null {
  const trimmed = raw.trim();
  if (!/^\d{1,5}$/.test(trimmed)) {
    return null;
  }
  const value = Number.parseInt(trimmed, 10);
  if (value < 1 || value > 65535) {
    return null;
  }
  return value;
}

export function formatIpcError(err: unknown): string {
  if (err && typeof err === "object" && "message" in err) {
    const payload = err as Partial<ErrorPayload>;
    if (payload.code && payload.message) {
      return `[${payload.code}] ${payload.message}`;
    }
    if (payload.message) {
      return String(payload.message);
    }
  }
  return err instanceof Error ? err.message : String(err);
}

export async function sessionConnect(
  request: ConnectRequest,
  onEvent: (event: TerminalEvent) => void,
): Promise<ConnectResponse> {
  const channel = new Channel<TerminalEvent>();
  channel.onmessage = onEvent;
  return invoke<ConnectResponse>("session_connect", {
    request,
    onEvent: channel,
  });
}

export async function sessionHostKeyDecision(
  challengeId: string,
  decision: HostKeyDecision,
): Promise<void> {
  await invoke("session_hostkey_decision", { challengeId, decision });
}

export async function sessionAuthReply(
  challengeId: string,
  answers: string[] | null,
): Promise<void> {
  await invoke("session_auth_reply", { challengeId, answers });
}

export async function sessionInput(
  sessionId: string,
  bytes: number[],
): Promise<void> {
  await invoke("session_input", { sessionId, data: bytes });
}

export async function sessionResize(
  sessionId: string,
  cols: number,
  rows: number,
): Promise<void> {
  await invoke("session_resize", { sessionId, cols, rows });
}

export async function sessionAck(
  sessionId: string,
  bytes: number,
): Promise<void> {
  await invoke("session_ack", { sessionId, bytes });
}

export async function sessionDisconnect(sessionId: string): Promise<void> {
  await invoke("session_disconnect", { sessionId });
}

export async function sessionTelemetry(
  sessionId: string,
): Promise<ServerTelemetry> {
  return invoke<ServerTelemetry>("session_telemetry", { sessionId });
}

export async function sessionListTmux(
  sessionId: string,
): Promise<TmuxProbeResult> {
  return invoke<TmuxProbeResult>("session_list_tmux", { sessionId });
}

/**
 * Builds a single-line, shell-injection-safe command to attach to a remote tmux session.
 */
export function buildTmuxAttachCommand(sessionName: string): string {
  const safeName = sessionName.replace(/[\r\n\x00-\x1f]/g, "").trim();
  if (!safeName) {
    return "tmux attach-session";
  }
  return `tmux attach-session -t ${quoteShellPath(safeName, "none")}`;
}
