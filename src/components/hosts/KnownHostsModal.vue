<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import {
  Check,
  CircleAlert,
  Copy,
  FingerprintPattern,
  LoaderCircle,
  Search,
  ShieldCheck,
  Trash2,
  X,
} from "@lucide/vue";
import { isTauriRuntime } from "@/api/health";
import {
  knownHostsClear,
  knownHostsDelete,
  knownHostsList,
} from "@/api/hosts";
import { formatIpcError } from "@/api/session";
import type { KnownHostEntry } from "@/types/host";

const props = defineProps<{
  open: boolean;
}>();

const emit = defineEmits<{
  close: [];
}>();

const dialogRef = ref<HTMLDialogElement | null>(null);
const entries = ref<KnownHostEntry[]>([]);
const loading = ref(false);
const errorText = ref<string | null>(null);
const searchQuery = ref("");
const confirmClear = ref(false);

const copiedKey = ref<string | null>(null);
const copyAnnouncement = ref("");
let lastAnnouncement = "";
let copyTimer: ReturnType<typeof setTimeout> | null = null;

function entryKey(item: KnownHostEntry): string {
  return `${item.hostname}:${item.port}:${item.keyType}`;
}

const filteredEntries = computed(() => {
  const q = searchQuery.value.trim().toLowerCase();
  if (!q) {
    return entries.value;
  }
  return entries.value.filter(
    (e) =>
      e.hostname.toLowerCase().includes(q) ||
      String(e.port).includes(q) ||
      e.keyType.toLowerCase().includes(q) ||
      e.fingerprintSha256.toLowerCase().includes(q),
  );
});

function formatTimestamp(sec: number): string {
  if (!sec) {
    return "—";
  }
  try {
    return new Date(sec * 1000).toLocaleString("zh-CN", {
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
    });
  } catch {
    return String(sec);
  }
}

async function refreshList() {
  if (!isTauriRuntime()) {
    entries.value = [];
    return;
  }
  loading.value = true;
  errorText.value = null;
  try {
    entries.value = await knownHostsList();
  } catch (err) {
    errorText.value = formatIpcError(err);
  } finally {
    loading.value = false;
  }
}

watch(
  () => props.open,
  async (isOpen) => {
    const dialog = dialogRef.value;
    if (!dialog) {
      return;
    }
    if (isOpen) {
      confirmClear.value = false;
      searchQuery.value = "";
      errorText.value = null;
      await nextTick();
      if (!dialog.open) {
        dialog.showModal();
      }
      await refreshList();
    } else if (dialog.open) {
      dialog.close("");
    }
  },
);

function handleClose() {
  if (dialogRef.value) {
    dialogRef.value.returnValue = "";
  }
  emit("close");
}

async function handleCopyFingerprint(item: KnownHostEntry) {
  const key = entryKey(item);
  if (copyTimer) {
    clearTimeout(copyTimer);
  }
  let ok = false;
  try {
    await navigator.clipboard.writeText(item.fingerprintSha256);
    ok = true;
  } catch {
    ok = false;
  }
  copiedKey.value = ok ? key : null;
  let msg = ok ? "已复制 SHA256 指纹" : "复制失败";
  if (msg === lastAnnouncement) {
    msg += "\u00A0";
  }
  lastAnnouncement = msg;
  copyAnnouncement.value = "";
  requestAnimationFrame(() => {
    copyAnnouncement.value = msg;
  });
  copyTimer = setTimeout(() => {
    copiedKey.value = null;
    copyAnnouncement.value = "";
    copyTimer = null;
  }, 2000);
}

async function handleDelete(item: KnownHostEntry) {
  errorText.value = null;
  try {
    await knownHostsDelete(item.hostname, item.port, item.keyType);
    entries.value = entries.value.filter((e) => entryKey(e) !== entryKey(item));
  } catch (err) {
    errorText.value = formatIpcError(err);
  }
}

async function handleClearAll() {
  errorText.value = null;
  try {
    await knownHostsClear();
    entries.value = [];
    confirmClear.value = false;
  } catch (err) {
    errorText.value = formatIpcError(err);
  }
}
</script>

<template>
  <dialog
    ref="dialogRef"
    class="modal-dialog modal-lg"
    aria-labelledby="kh-mgr-title"
    @close="handleClose"
  >
    <header class="modal-header">
      <div class="modal-header-icon is-accent" aria-hidden="true">
        <FingerprintPattern />
      </div>
      <div class="modal-heading">
        <h1 id="kh-mgr-title" class="modal-title">已知主机指纹（known_hosts）</h1>
        <p class="modal-subtitle">
          TOFU 首次连接确认后保存的服务器公钥指纹；服务器重装系统后可移除旧记录重新核验
        </p>
      </div>
      <button
        type="button"
        class="btn btn-ghost btn-icon btn-sm modal-close"
        title="关闭"
        aria-label="关闭"
        @click="emit('close')"
      >
        <X />
      </button>
    </header>

    <div class="modal-body">
      <div class="kh-toolbar">
        <div class="input-icon-wrap kh-search">
          <Search aria-hidden="true" />
          <input
            v-model="searchQuery"
            type="search"
            placeholder="搜索主机地址、端口、算法或 SHA256 指纹…"
            aria-label="搜索已知主机指纹"
          />
        </div>
        <span class="badge badge-pill num">{{ filteredEntries.length }} 条</span>
        <span class="copy-live" :class="{ 'is-visible': Boolean(copyAnnouncement) }" role="status">
          {{ copyAnnouncement }}
        </span>
      </div>

      <p v-if="errorText" class="err-msg" role="alert">
        <CircleAlert :size="14" aria-hidden="true" />
        {{ errorText }}
      </p>

      <div v-if="loading" class="empty-state">
        <span class="empty-icon" aria-hidden="true"><LoaderCircle class="spin" /></span>
        <p>正在读取 known_hosts…</p>
      </div>
      <div v-else-if="filteredEntries.length === 0" class="empty-state">
        <span class="empty-icon" aria-hidden="true"><ShieldCheck /></span>
        <p>{{ searchQuery.trim() ? "没有匹配的主机指纹记录" : "尚无已保存的主机指纹记录" }}</p>
      </div>
      <ul v-else class="list kh-list">
        <li v-for="item in filteredEntries" :key="entryKey(item)" class="kh-row">
          <div class="kh-main">
            <div class="kh-head">
              <strong class="mono">{{ item.hostname }}:{{ item.port }}</strong>
              <span class="badge">{{ item.keyType }}</span>
            </div>
            <code class="kh-fp">{{ item.fingerprintSha256 }}</code>
            <div class="kh-meta">
              <span>首次信任：{{ formatTimestamp(item.firstSeenAt) }}</span>
              <span>最近连接：{{ formatTimestamp(item.lastSeenAt) }}</span>
            </div>
          </div>
          <div class="kh-ops">
            <button
              type="button"
              class="btn btn-ghost btn-icon btn-sm"
              :title="copiedKey === entryKey(item) ? '已复制指纹' : '复制 SHA256 指纹'"
              :aria-label="`复制 ${item.hostname}:${item.port} 的 SHA256 指纹`"
              @click="handleCopyFingerprint(item)"
            >
              <Check v-if="copiedKey === entryKey(item)" class="is-copied" aria-hidden="true" />
              <Copy v-else aria-hidden="true" />
            </button>
            <button
              type="button"
              class="btn btn-danger-ghost btn-icon btn-sm"
              title="删除此指纹记录"
              :aria-label="`删除 ${item.hostname}:${item.port} 的指纹记录`"
              @click="handleDelete(item)"
            >
              <Trash2 aria-hidden="true" />
            </button>
          </div>
        </li>
      </ul>
    </div>

    <footer class="modal-actions">
      <template v-if="entries.length > 0">
        <template v-if="confirmClear">
          <span class="clear-warn">确认清空全部 {{ entries.length }} 条指纹？</span>
          <button type="button" class="btn btn-danger btn-sm" @click="handleClearAll">
            确认清空
          </button>
          <button type="button" class="btn btn-sm" autofocus @click="confirmClear = false">
            取消
          </button>
        </template>
        <button
          v-else
          type="button"
          class="btn btn-danger-ghost btn-sm"
          @click="confirmClear = true"
        >
          <Trash2 :size="14" aria-hidden="true" />
          清空全部指纹
        </button>
      </template>
      <span class="spacer" />
      <button type="button" class="btn btn-primary" @click="emit('close')">完成</button>
    </footer>
  </dialog>
</template>

<style scoped>
.kh-toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
}

.kh-search {
  flex: 1 1 auto;
  min-width: 0;
}

.copy-live {
  font-size: var(--fs-xs);
  color: var(--success);
  white-space: nowrap;
  opacity: 0;
  transition: opacity var(--dur-fast) var(--ease-out);
}

.copy-live.is-visible {
  opacity: 1;
}

.kh-list {
  max-height: 400px;
  overflow-y: auto;
}

.kh-row {
  align-items: flex-start;
  justify-content: space-between;
}

.kh-main {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
  flex: 1 1 auto;
}

.kh-head {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.kh-head strong {
  min-width: 0;
  overflow-wrap: anywhere;
}

.kh-fp {
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  word-break: break-all;
}

.kh-meta {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
  font-size: var(--fs-xs);
  color: var(--text-faint);
}

.kh-ops {
  display: flex;
  align-items: center;
  gap: 4px;
  flex: none;
}

.is-copied {
  color: var(--success);
}

.clear-warn {
  font-size: var(--fs-sm);
  color: var(--danger);
}

/* Phones: the search box keeps a usable width (count / copy notice wrap
   below it) and the clear-all confirmation gets its own line. */
@media (max-width: 768px) {
  .kh-toolbar {
    flex-wrap: wrap;
  }

  .kh-search {
    flex-basis: 200px;
  }

  .clear-warn {
    flex: 1 1 100%;
  }
}
</style>
