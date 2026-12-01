<script setup lang="ts">
import { computed, nextTick, reactive, ref, watch } from "vue";
import { CircleAlert, LoaderCircle, Shield, X } from "@lucide/vue";
import type { SftpEntry } from "@/api/completion";
import { formatIpcError } from "@/api/session";
import { sftpChmod } from "@/api/sftp";
import {
  bitsToMode,
  formatOctalMode,
  formatSymbolicMode,
  modeToBits,
  parseOctalMode,
} from "@/utils/permissions";

const props = defineProps<{
  sessionId: string | null;
  entries: SftpEntry[];
}>();

const emit = defineEmits<{
  close: [];
  updated: [paths: string[], mode: number];
}>();

const dialogRef = ref<HTMLDialogElement | null>(null);
const octalInputRef = ref<HTMLInputElement | null>(null);

const specialBits = ref(0);
const bits = reactive(modeToBits(0o644));
const octalInput = ref("644");
const saving = ref(false);
const errorText = ref<string | null>(null);

const presets = [
  { label: "644 文件默认", mode: 0o644 },
  { label: "755 目录/脚本", mode: 0o755 },
  { label: "600 仅属主读写", mode: 0o600 },
  { label: "700 私有目录", mode: 0o700 },
];

const isOpen = computed(() => props.entries.length > 0);
const isBatch = computed(() => props.entries.length > 1);
const primaryEntry = computed(() => props.entries[0] ?? null);
const computedMode = computed(() => bitsToMode(bits, specialBits.value));
const symbolicPreview = computed(() => formatSymbolicMode(computedMode.value));

function syncFromMode(mode: number) {
  specialBits.value = mode & 0o7000;
  Object.assign(bits, modeToBits(mode));
  octalInput.value = formatOctalMode(mode);
}

watch(
  () => props.entries,
  async (targets) => {
    const dialog = dialogRef.value;
    if (!dialog) {
      return;
    }
    if (targets.length > 0) {
      errorText.value = null;
      saving.value = false;
      const first = targets[0];
      const initial =
        first.permissions !== null
          ? first.permissions & 0o7777
          : first.isDir
            ? 0o755
            : 0o644;
      syncFromMode(initial);
      await nextTick();
      if (!dialog.open) {
        dialog.showModal();
      }
      octalInputRef.value?.focus();
      octalInputRef.value?.select();
    } else if (dialog.open) {
      dialog.close("");
    }
  },
  { immediate: true },
);

function handleBitToggle() {
  octalInput.value = formatOctalMode(bitsToMode(bits, specialBits.value));
  errorText.value = null;
}

function handleOctalInput() {
  const parsed = parseOctalMode(octalInput.value);
  if (parsed !== null) {
    specialBits.value = parsed & 0o7000;
    Object.assign(bits, modeToBits(parsed));
    errorText.value = null;
  }
}

function applyPreset(mode: number) {
  syncFromMode(mode);
  errorText.value = null;
}

function handleDialogClose() {
  if (dialogRef.value) {
    dialogRef.value.returnValue = "";
  }
  if (isOpen.value) {
    emit("close");
  }
}

async function handleSubmit() {
  if (!props.sessionId || props.entries.length === 0) {
    return;
  }
  const parsed = parseOctalMode(octalInput.value);
  if (parsed === null) {
    errorText.value = "请输入有效的 3 或 4 位八进制权限（例如 644、755、0600）。";
    octalInputRef.value?.focus();
    return;
  }

  saving.value = true;
  errorText.value = null;
  const succeeded: string[] = [];
  const failures: string[] = [];
  try {
    for (const target of props.entries) {
      try {
        await sftpChmod(props.sessionId, target.fullPath, parsed);
        succeeded.push(target.fullPath);
      } catch (err) {
        failures.push(`${target.name}: ${formatIpcError(err)}`);
      }
    }
    if (succeeded.length > 0) {
      emit("updated", succeeded, parsed);
    }
    if (failures.length > 0) {
      errorText.value =
        succeeded.length > 0
          ? `已完成 ${succeeded.length}/${props.entries.length} 项；失败：${failures[0]}`
          : failures[0];
    } else {
      emit("close");
    }
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <dialog
    ref="dialogRef"
    class="modal-dialog modal-sm"
    aria-labelledby="chmod-title"
    @close="handleDialogClose"
  >
    <header class="modal-header">
      <div class="modal-header-icon is-accent" aria-hidden="true">
        <Shield />
      </div>
      <div class="modal-heading">
        <h1 id="chmod-title" class="modal-title">
          {{ isBatch ? `批量修改权限（${props.entries.length} 项）` : "修改文件权限（chmod）" }}
        </h1>
        <p
          v-if="isBatch"
          class="modal-subtitle chmod-path"
          :title="props.entries.map((e) => e.name).join(', ')"
        >
          将为选中的 {{ props.entries.length }} 个文件/目录统一设置权限
        </p>
        <p
          v-else-if="primaryEntry"
          class="modal-subtitle mono chmod-path"
          :title="primaryEntry.fullPath"
        >
          {{ primaryEntry.fullPath }}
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

    <form class="modal-form" @submit.prevent="handleSubmit">
      <div class="chmod-top">
        <div class="field chmod-octal-field">
          <label for="chmod-octal">八进制权限</label>
          <input
            id="chmod-octal"
            ref="octalInputRef"
            v-model="octalInput"
            class="mono"
            type="text"
            inputmode="numeric"
            maxlength="4"
            autocorrect="off"
            autocapitalize="none"
            spellcheck="false"
            autofocus
            @input="handleOctalInput"
          />
        </div>
        <div class="chmod-preview">
          <span class="field-label">符号预览</span>
          <code class="chmod-sym">{{ !isBatch && primaryEntry?.isDir ? "d" : "-" }}{{ symbolicPreview }}</code>
        </div>
      </div>

      <table class="chmod-grid" aria-label="权限位矩阵">
        <thead>
          <tr>
            <th scope="col">角色</th>
            <th scope="col">读取 (r)</th>
            <th scope="col">写入 (w)</th>
            <th scope="col">执行 (x)</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <th scope="row">所有者 (Owner)</th>
            <td><input v-model="bits.ownerRead" type="checkbox" aria-label="所有者可读" @change="handleBitToggle" /></td>
            <td><input v-model="bits.ownerWrite" type="checkbox" aria-label="所有者可写" @change="handleBitToggle" /></td>
            <td><input v-model="bits.ownerExec" type="checkbox" aria-label="所有者可执行" @change="handleBitToggle" /></td>
          </tr>
          <tr>
            <th scope="row">用户组 (Group)</th>
            <td><input v-model="bits.groupRead" type="checkbox" aria-label="用户组可读" @change="handleBitToggle" /></td>
            <td><input v-model="bits.groupWrite" type="checkbox" aria-label="用户组可写" @change="handleBitToggle" /></td>
            <td><input v-model="bits.groupExec" type="checkbox" aria-label="用户组可执行" @change="handleBitToggle" /></td>
          </tr>
          <tr>
            <th scope="row">其他人 (Other)</th>
            <td><input v-model="bits.otherRead" type="checkbox" aria-label="其他人可读" @change="handleBitToggle" /></td>
            <td><input v-model="bits.otherWrite" type="checkbox" aria-label="其他人可写" @change="handleBitToggle" /></td>
            <td><input v-model="bits.otherExec" type="checkbox" aria-label="其他人可执行" @change="handleBitToggle" /></td>
          </tr>
        </tbody>
      </table>

      <div class="chmod-presets" role="group" aria-label="常用权限预设">
        <button
          v-for="p in presets"
          :key="p.mode"
          type="button"
          class="btn btn-sm"
          @click="applyPreset(p.mode)"
        >
          {{ p.label }}
        </button>
      </div>

      <p v-if="errorText" class="err-msg" role="alert">
        <CircleAlert :size="14" aria-hidden="true" />
        {{ errorText }}
      </p>

      <footer class="actions">
        <button type="button" class="btn" :disabled="saving" @click="emit('close')">取消</button>
        <button type="submit" class="btn btn-primary" :disabled="saving">
          <LoaderCircle v-if="saving" :size="14" class="spin" aria-hidden="true" />
          {{ saving ? "应用中…" : isBatch ? `批量应用到 ${props.entries.length} 项` : "应用权限" }}
        </button>
      </footer>
    </form>
  </dialog>
</template>

<style scoped>
.chmod-path {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.chmod-top {
  display: grid;
  grid-template-columns: 1fr auto;
  align-items: end;
  gap: 12px;
}

.chmod-preview {
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.chmod-sym {
  display: inline-flex;
  align-items: center;
  height: var(--control-h);
  padding: 0 10px;
  border: 1px solid var(--border-color);
  border-radius: var(--radius-md);
  background: var(--bg-sunken);
  font-family: var(--font-mono);
  font-size: var(--fs-md);
  color: var(--accent);
  letter-spacing: 0.04em;
}

.chmod-grid {
  width: 100%;
  border-collapse: collapse;
  border: 1px solid var(--border-color);
  border-radius: var(--radius-md);
  overflow: hidden;
  background: var(--bg-surface);
  font-size: var(--fs-sm);
}

.chmod-grid th,
.chmod-grid td {
  padding: 8px 10px;
  border-top: 1px solid var(--border-subtle);
  text-align: center;
}

.chmod-grid thead th {
  border-top: 0;
  background: var(--bg-sunken);
  color: var(--text-muted);
  font-size: var(--fs-xs);
  font-weight: 600;
}

.chmod-grid tbody th {
  text-align: left;
  font-weight: 500;
  color: var(--text-primary);
}

.chmod-presets {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

/* Phones: show the full target path (no hover tooltip on touch) and give the bit matrix
   touch-sized checkboxes without widening the dialog. */
@media (max-width: 768px), (pointer: coarse) and (max-height: 540px) {
  .chmod-path {
    white-space: normal;
    overflow-wrap: anywhere;
  }

  .chmod-grid th,
  .chmod-grid td {
    padding: 8px 4px;
  }

  .chmod-grid tbody th {
    padding-inline-start: 10px;
  }

  .chmod-grid input[type="checkbox"] {
    width: 22px;
    height: 22px;
    margin: 0;
    vertical-align: middle;
  }

  .chmod-presets .btn {
    flex: 1 1 calc(50% - 3px);
  }
}
</style>
