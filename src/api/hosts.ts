import { invoke } from "@tauri-apps/api/core";
import type {
  BundleImportSummary,
  CredentialMeta,
  HostConfig,
  HostGroup,
  HostTreeSnapshot,
  ImportedSshHost,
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
  keepaliveSec?: number;
  historyEnabled?: boolean;
  tags?: string[];
  notes?: string;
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
