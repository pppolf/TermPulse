export interface HostGroup {
  id: string;
  parentId: string | null;
  name: string;
  sortOrder: number;
  createdAt: number;
  updatedAt: number;
}

export type CredentialAuthType = "password" | "private_key" | "agent" | "keyboard_interactive";

export interface CredentialMeta {
  id: string;
  name: string;
  authType: CredentialAuthType;
  secretRef: string | null;
  keyFingerprint: string | null;
  hasPassphrase: boolean;
  createdAt: number;
  updatedAt: number;
}

export type ProxyKind = "socks5" | "http";

export interface ProxyConfig {
  kind: ProxyKind;
  host: string;
  port: number;
  username?: string | null;
  hasPassword?: boolean;
}

export type PortForwardKind = "local" | "remote" | "dynamic";

export interface PortForwardRule {
  id: string;
  hostId: string;
  name: string;
  kind: PortForwardKind;
  bindHost: string;
  bindPort: number;
  targetHost: string;
  targetPort: number;
  autoStart: boolean;
  createdAt: number;
  updatedAt: number;
}

export interface StartPortForwardSpec {
  ruleId?: string | null;
  name: string;
  kind: PortForwardKind;
  bindHost: string;
  bindPort: number;
  targetHost: string;
  targetPort: number;
}

export interface ActivePortForwardInfo {
  forwardId: string;
  ruleId: string | null;
  name: string;
  kind: PortForwardKind;
  bindHost: string;
  bindPort: number;
  targetHost: string;
  targetPort: number;
  activeConnections: number;
  totalConnections: number;
  bytesTx: number;
  bytesRx: number;
}

export interface HostConfig {
  id: string;
  groupId: string | null;
  name: string;
  hostname: string;
  port: number;
  username: string;
  credentialId: string | null;
  jumpHostId: string | null;
  proxyJson: string | null;
  keepaliveSec: number;
  historyEnabled: boolean;
  tags: string[];
  notes: string;
  createdAt: number;
  updatedAt: number;
}

export interface HostTreeSnapshot {
  groups: HostGroup[];
  hosts: HostConfig[];
  credentials: CredentialMeta[];
}

export interface ImportedSshHost {
  alias: string;
  hostname: string;
  port: number;
  username: string;
  identityFile: string | null;
  proxyJump: string | null;
}

export interface KnownHostEntry {
  hostname: string;
  port: number;
  keyType: string;
  fingerprintSha256: string;
  publicKeyOpenssh: string;
  firstSeenAt: number;
  lastSeenAt: number;
}

export interface VaultStatus {
  backend: string;
  osKeyringAvailable: boolean;
  usingFallback: boolean;
  vaultExists: boolean;
  unlocked: boolean;
  legacyKeyDetected: boolean;
}

export interface BundleImportSummary {
  groupsImported: number;
  credentialsImported: number;
  hostsImported: number;
  snippetsImported: number;
}

export interface Snippet {
  id: string;
  title: string;
  command: string;
  scopeType: "global" | "group" | "host";
  scopeId: string | null;
  tags: string[];
  useCount: number;
  createdAt: number;
  updatedAt: number;
}

export interface HistoryEntry {
  id: string;
  hostId: string;
  username: string;
  command: string;
  commandHead: string;
  useCount: number;
  lastUsedAt: number;
}

export type TerminalThemeId =
  | "slate"
  | "dracula"
  | "nord"
  | "onedark"
  | "solarized-light";

export interface AppSettings {
  fontSize: number;
  scrollback: number;
  terminalTheme: TerminalThemeId;
  enableWebgl: boolean;
  enableInlinePopup: boolean;
  ctrlEnterDirectRun: boolean;
  defaultHistoryEnabled: boolean;
  copyOnSelect: boolean;
  rightClickPaste: boolean;
  mobileAutoProbeOnResume: boolean;
  mobileKeepAliveNotification: boolean;
  mobileBiometricUnlock: boolean;
  customSpecsJson: string;
}

export const DEFAULT_APP_SETTINGS: AppSettings = {
  fontSize: 14,
  scrollback: 10000,
  terminalTheme: "slate",
  enableWebgl: false,
  enableInlinePopup: true,
  ctrlEnterDirectRun: false,
  defaultHistoryEnabled: false,
  copyOnSelect: false,
  rightClickPaste: false,
  mobileAutoProbeOnResume: true,
  mobileKeepAliveNotification: true,
  mobileBiometricUnlock: false,
  customSpecsJson: "",
};
