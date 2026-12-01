import { invoke } from "@tauri-apps/api/core";
import type {
  BundleImportSummary,
  CredentialMeta,
  HostConfig,
  HostEnvColor,
  HostGroup,
  HostTreeSnapshot,
  ImportedSshHost,
  KnownHostEntry,
  VaultStatus,
} from "@/types/host";

export async function hostListTree(): Promise<HostTreeSnapshot> {
  return invoke<HostTreeSnapshot>("host_list_tree");
}

export async function hostGroupUpsert(request: {
  id?: string | null;
  parentId?: string | null;
  name: string;
  sortOrder?: number;
}): Promise<HostGroup> {
  return invoke<HostGroup>("host_group_upsert", { request });
}

export async function hostGroupDelete(id: string): Promise<void> {
  await invoke("host_group_delete", { id });
}

export async function hostUpsert(request: {
  id?: string | null;
  groupId?: string | null;
  name: string;
  hostname: string;
  port: number;
  username: string;
  credentialId?: string | null;
  jumpHostId?: string | null;
  proxyJson?: string | null;
  proxyPassword?: string | null;
  clearProxyPassword?: boolean;
  keepaliveSec?: number;
  historyEnabled?: boolean;
  tags?: string[];
  notes?: string;
  startupCommand?: string;
  envColor?: HostEnvColor;
  autoReconnect?: boolean;
}): Promise<HostConfig> {
  return invoke<HostConfig>("host_upsert", { request });
}

export async function hostDelete(id: string): Promise<void> {
  await invoke("host_delete", { id });
}

export async function credentialUpsert(request: {
  id?: string | null;
  name: string;
  authType: string;
  secretValue?: string | null;
  passphrase?: string | null;
}): Promise<CredentialMeta> {
  return invoke<CredentialMeta>("credential_upsert", { request });
}

export async function credentialDelete(id: string): Promise<void> {
  await invoke("credential_delete", { id });
}

export async function importSshConfigPreview(
  customPath?: string,
): Promise<ImportedSshHost[]> {
  return invoke<ImportedSshHost[]>("import_ssh_config_preview", {
    customPath: customPath ?? null,
  });
}

export async function importSshHostsCommit(
  hosts: ImportedSshHost[],
  groupName?: string,
): Promise<number> {
  return invoke<number>("import_ssh_hosts_commit", {
    hosts,
    groupName: groupName ?? null,
  });
}

export async function exportEncryptedBundle(
  filePath: string,
  passphrase: string,
  includeSecrets: boolean,
): Promise<void> {
  await invoke("export_encrypted_bundle", {
    filePath,
    passphrase,
    includeSecrets,
  });
}

export async function importEncryptedBundle(
  filePath: string,
  passphrase: string,
): Promise<BundleImportSummary> {
  return invoke<BundleImportSummary>("import_encrypted_bundle", {
    filePath,
    passphrase,
  });
}

export async function settingsGet(key: string): Promise<string | null> {
  return invoke<string | null>("settings_get", { key });
}

export async function settingsSet(
  key: string,
  valueJson: string,
): Promise<void> {
  await invoke("settings_set", { key, valueJson });
}

export async function readLocalKeyFile(filePath: string): Promise<string> {
  return invoke<string>("read_local_key_file", { filePath });
}

export async function exportSessionLog(
  filePath: string,
  content: string,
): Promise<number> {
  return invoke<number>("export_session_log", { filePath, content });
}

export async function openExternalUrl(url: string): Promise<void> {
  const trimmed = url.trim();
  if (!/^https?:\/\//i.test(trimmed)) {
    return;
  }
  const bridge =
    typeof window !== "undefined"
      ? (window as unknown as { TermPulseNative?: { openExternalUrl?: (u: string) => boolean } })
          .TermPulseNative
      : undefined;
  if (bridge?.openExternalUrl) {
    try {
      if (bridge.openExternalUrl(trimmed)) {
        return;
      }
    } catch {
      // fall through
    }
  }
  if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
    try {
      await invoke("open_external_url", { url: trimmed });
      return;
    } catch {
      // fall through
    }
  }
  if (typeof window !== "undefined") {
    window.open(trimmed, "_blank", "noopener,noreferrer");
  }
}

export async function knownHostsList(): Promise<KnownHostEntry[]> {
  return invoke<KnownHostEntry[]>("known_hosts_list");
}

export async function knownHostsDelete(
  hostname: string,
  port: number,
  keyType: string,
): Promise<boolean> {
  return invoke<boolean>("known_hosts_delete", { hostname, port, keyType });
}

export async function knownHostsClear(): Promise<number> {
  return invoke<number>("known_hosts_clear");
}

export async function vaultStatus(): Promise<VaultStatus> {
  return invoke<VaultStatus>("vault_status");
}

export async function vaultSetupPassphrase(passphrase: string): Promise<VaultStatus> {
  return invoke<VaultStatus>("vault_setup_passphrase", { passphrase });
}

export async function vaultUnlock(passphrase: string): Promise<VaultStatus> {
  return invoke<VaultStatus>("vault_unlock", { passphrase });
}

export async function vaultChangePassphrase(
  oldPassphrase: string | null,
  newPassphrase: string,
): Promise<VaultStatus> {
  return invoke<VaultStatus>("vault_change_passphrase", {
    oldPassphrase,
    newPassphrase,
  });
}

export async function vaultLock(): Promise<VaultStatus> {
  return invoke<VaultStatus>("vault_lock");
}
