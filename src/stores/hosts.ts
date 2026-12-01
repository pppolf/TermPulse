import { computed, ref } from "vue";
import { defineStore } from "pinia";
import { isTauriRuntime } from "@/api/health";
import {
  credentialDelete,
  credentialUpsert,
  hostDelete,
  hostGroupDelete,
  hostGroupUpsert,
  hostListTree,
  hostUpsert,
  settingsGet,
  settingsSet,
  vaultStatus as fetchVaultStatus,
} from "@/api/hosts";
import { snippetDelete, snippetList, snippetUpsert } from "@/api/completion";
import { parseCustomCommandSpecs, type CommandSpec } from "@/completion/specs";
import {
  DEFAULT_APP_SETTINGS,
  type AppSettings,
  type CredentialMeta,
  type HostConfig,
  type HostGroup,
  type Snippet,
  type VaultStatus,
} from "@/types/host";

const SETTINGS_KEY = "app_preferences_v1";

export const useHostsStore = defineStore("hosts", () => {
  const groups = ref<HostGroup[]>([]);
  const hosts = ref<HostConfig[]>([]);
  const credentials = ref<CredentialMeta[]>([]);
  const snippets = ref<Snippet[]>([]);
  const settings = ref<AppSettings>({ ...DEFAULT_APP_SETTINGS });
  const vault = ref<VaultStatus | null>(null);
  const searchQuery = ref("");
  const loading = ref(false);

  const customSpecs = computed<CommandSpec[]>(() => {
    try {
      return parseCustomCommandSpecs(settings.value.customSpecsJson);
    } catch {
      return [];
    }
  });

  const filteredHosts = computed(() => {
    const q = searchQuery.value.trim().toLowerCase();
    if (!q) {
      return hosts.value;
    }
    return hosts.value.filter(
      (h) =>
        h.name.toLowerCase().includes(q) ||
        h.hostname.toLowerCase().includes(q) ||
        h.username.toLowerCase().includes(q) ||
        h.envColor.toLowerCase().includes(q) ||
        h.tags.some((t) => t.toLowerCase().includes(q)),
    );
  });

  async function refreshAll() {
    if (!isTauriRuntime()) {
      return;
    }
    loading.value = true;
    try {
      const [tree, snips, rawSettings, vStatus] = await Promise.all([
        hostListTree(),
        snippetList(),
        settingsGet(SETTINGS_KEY),
        fetchVaultStatus().catch(() => null),
      ]);
      groups.value = tree.groups;
      hosts.value = tree.hosts;
      credentials.value = tree.credentials;
      snippets.value = snips;
      if (vStatus) {
        vault.value = vStatus;
      }
      if (rawSettings) {
        try {
          const parsed = JSON.parse(rawSettings) as Partial<AppSettings>;
          settings.value = { ...DEFAULT_APP_SETTINGS, ...parsed };
        } catch {
          // keep default settings on malformed JSON
        }
      }
    } finally {
      loading.value = false;
    }
  }

  async function saveGroup(name: string, id?: string | null, parentId?: string | null) {
    const saved = await hostGroupUpsert({ id, parentId, name });
    await refreshAll();
    return saved;
  }

  async function removeGroup(id: string) {
    await hostGroupDelete(id);
    await refreshAll();
  }

  async function saveHost(payload: Parameters<typeof hostUpsert>[0]) {
    const saved = await hostUpsert(payload);
    await refreshAll();
    return saved;
  }

  async function removeHost(id: string) {
    await hostDelete(id);
    await refreshAll();
  }

  async function saveCredential(payload: Parameters<typeof credentialUpsert>[0]) {
    const saved = await credentialUpsert(payload);
    await refreshAll();
    return saved;
  }

  async function removeCredential(id: string) {
    await credentialDelete(id);
    await refreshAll();
  }

  async function saveSnippet(payload: Parameters<typeof snippetUpsert>[0]) {
    const saved = await snippetUpsert(payload);
    await refreshAll();
    return saved;
  }

  async function removeSnippet(id: string) {
    await snippetDelete(id);
    await refreshAll();
  }

  async function saveSettings(next: AppSettings) {
    settings.value = { ...next };
    if (isTauriRuntime()) {
      await settingsSet(SETTINGS_KEY, JSON.stringify(next));
    }
  }

  function findHostById(id: string | null): HostConfig | undefined {
    if (!id) {
      return undefined;
    }
    return hosts.value.find((h) => h.id === id);
  }

  function findCredentialById(id: string | null): CredentialMeta | undefined {
    if (!id) {
      return undefined;
    }
    return credentials.value.find((c) => c.id === id);
  }

  async function refreshVaultStatus() {
    if (!isTauriRuntime()) {
      return null;
    }
    const next = await fetchVaultStatus();
    vault.value = next;
    return next;
  }

  function setVaultStatus(next: VaultStatus) {
    vault.value = next;
  }

  return {
    groups,
    hosts,
    credentials,
    snippets,
    settings,
    vault,
    searchQuery,
    loading,
    customSpecs,
    filteredHosts,
    refreshAll,
    refreshVaultStatus,
    setVaultStatus,
    saveGroup,
    removeGroup,
    saveHost,
    removeHost,
    saveCredential,
    removeCredential,
    saveSnippet,
    removeSnippet,
    saveSettings,
    findHostById,
    findCredentialById,
  };
});
