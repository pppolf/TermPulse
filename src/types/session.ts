export type AuthType = "password" | "private_key" | "agent" | "keyboard_interactive";

export type SessionState =
  | "connecting"
  | "verifying_host_key"
  | "authenticating"
  | "connected"
  | "disconnected";

export type HostKeyStatus = "new" | "changed";

export type HostKeyDecision = "accept_and_save" | "accept_once" | "reject";

export interface HostKeyChallenge {
  hostname: string;
  port: number;
  keyType: string;
  status: HostKeyStatus;
  newFingerprint: string;
  oldFingerprint: string | null;
  publicKeyOpenssh: string;
}

export interface KeyboardInteractivePromptField {
  prompt: string;
  echo: boolean;
}

export interface KeyboardInteractiveChallenge {
  hostname: string;
  port: number;
  username: string;
  name: string;
  instructions: string;
  prompts: KeyboardInteractivePromptField[];
}

export interface ConnectRequest {
  hostId?: string;
  credentialId?: string;
  jumpHostId?: string;
  hostname: string;
  port: number;
  username: string;
  authType: AuthType;
  password?: string;
  privateKeyPem?: string;
  passphrase?: string;
  keepaliveSec?: number;
  cols?: number;
  rows?: number;
}

export interface ConnectResponse {
  sessionId: string;
}

export interface ErrorPayload {
  code: string;
  message: string;
}

export interface DiskMetrics {
  mount: string;
  filesystem: string;
  totalBytes: number;
  usedBytes: number;
  usedPercent: number;
}

export interface RunningService {
  name: string;
  state: string;
  source: "systemd" | "openrc" | "process" | string;
  description: string;
  pid: number | null;
  user: string | null;
  cpuPercent: number | null;
  memPercent: number | null;
}

export interface ContainerInfo {
  id: string;
  name: string;
  image: string;
  status: string;
  ports: string;
}

export interface GpuMetrics {
  index: number;
  name: string;
  vendor: "nvidia" | "amd" | string;
  utilizationPercent: number | null;
  memUsedBytes: number | null;
  memTotalBytes: number | null;
  memPercent: number | null;
  tempCelsius: number | null;
  powerDrawWatts: number | null;
  powerLimitWatts: number | null;
}

export interface TelemetrySamplePoint {
  sampledAtMs: number;
  cpuPercent: number | null;
  gpuPercent: number | null;
  memPercent: number;
  netRxBps: number | null;
  netTxBps: number | null;
}

export interface TmuxSessionInfo {
  name: string;
  windows: number;
  attached: boolean;
  createdAt: number | null;
  lastActivity: number | null;
}

export interface TmuxProbeResult {
  available: boolean;
  sessions: TmuxSessionInfo[];
}

export interface ServerTelemetry {
  hostname: string;
  osName: string;
  kernel: string;
  arch: string;
  cpuCores: number;
  cpuPercent: number | null;
  loadAvg: [number, number, number];
  uptimeSecs: number;
  memTotalBytes: number;
  memUsedBytes: number;
  memPercent: number;
  swapTotalBytes: number;
  swapUsedBytes: number;
  swapPercent: number;
  disks: DiskMetrics[];
  gpus: GpuMetrics[];
  netRxBps: number | null;
  netTxBps: number | null;
  serviceSource: string;
  services: RunningService[];
  containers: ContainerInfo[];
  sampledAtMs: number;
}

export type TerminalEvent =
  | {
      type: "output";
      sessionId: string;
      seq: number;
      data: number[];
    }
  | {
      type: "state_changed";
      sessionId: string;
      state: SessionState;
      reason: string | null;
    }
  | {
      type: "host_key_prompt";
      sessionId: string;
      challengeId: string;
      challenge: HostKeyChallenge;
    }
  | {
      type: "auth_prompt";
      sessionId: string;
      challengeId: string;
      challenge: KeyboardInteractiveChallenge;
    }
  | {
      type: "closed";
      sessionId: string;
      exitStatus: number | null;
      reason: string | null;
    };
