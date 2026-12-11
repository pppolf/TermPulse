<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import {
  Activity,
  ArrowDown,
  ArrowUp,
  Check,
  CircleAlert,
  Clock,
  Container,
  Copy,
  Cpu,
  Gauge,
  Gpu,
  HardDrive,
  Info,
  Layers,
  LoaderCircle,
  MemoryStick,
  Network,
  Pause,
  Play,
  RefreshCw,
  ScrollText,
  Search,
  Server,
  SquareTerminal,
  Thermometer,
  Unplug,
  Zap,
} from "@lucide/vue";
import { quoteShellPath } from "@/completion/quoting";
import { useI18n } from "@/i18n";
import type {
  ContainerInfo,
  RunningService,
  ServerTelemetry,
  TelemetrySamplePoint,
} from "@/types/session";
import { averageGpuUtilization, buildSparklineGeometry } from "@/utils/sparkline";

const props = defineProps<{
  connected: boolean;
  hostTitle: string | null;
  hostAddress?: string | null;
  hostPort?: number | null;
  telemetry: ServerTelemetry | null;
  history?: TelemetrySamplePoint[];
  error: string | null;
  loading: boolean;
  paused: boolean;
}>();

const emit = defineEmits<{
  refresh: [];
  togglePause: [];
  fillCommand: [command: string];
}>();

const { t, locale } = useI18n();
const serviceFilter = ref("");
const containerFilter = ref("");
const copiedIp = ref(false);
let copiedTimer: ReturnType<typeof setTimeout> | null = null;

const SPARK_W = 220;
const SPARK_H = 30;

const cpuSparkline = computed(() =>
  buildSparklineGeometry(
    (props.history ?? []).map((p) => p.cpuPercent),
    SPARK_W,
    SPARK_H,
    { fixedMax: 100 },
  ),
);

const gpus = computed(() => props.telemetry?.gpus ?? []);

const avgGpuPercent = computed(() => averageGpuUtilization(gpus.value));

const gpuSparkline = computed(() =>
  buildSparklineGeometry(
    (props.history ?? []).map((p) => p.gpuPercent),
    SPARK_W,
    SPARK_H,
    { fixedMax: 100 },
  ),
);

const gpuTotalVram = computed<{ used: number; total: number } | null>(() => {
  let used = 0;
  let total = 0;
  for (const g of gpus.value) {
    if (g.memUsedBytes !== null && g.memTotalBytes !== null && g.memTotalBytes > 0) {
      used += g.memUsedBytes;
      total += g.memTotalBytes;
    }
  }
  return total > 0 ? { used, total } : null;
});

const gpuInspectCmd = computed(() =>
  gpus.value[0]?.vendor === "amd" ? "rocm-smi" : "nvidia-smi",
);

function inspectGpu() {
  emit("fillCommand", gpuInspectCmd.value);
}

function shortGpuName(name: string): string {
  return name.replace(/^NVIDIA\s+/i, "").trim() || name;
}

function formatPercentCompact(pct: number): string {
  return Number.isInteger(pct) ? pct.toFixed(0) : pct.toFixed(1);
}

function tempLevel(temp: number | null | undefined): "warn" | "danger" | undefined {
  if (temp === null || temp === undefined) {
    return undefined;
  }
  if (temp >= 85) {
    return "danger";
  }
  if (temp >= 75) {
    return "warn";
  }
  return undefined;
}

function formatPower(
  draw: number | null,
  limit: number | null,
  compact = false,
): string | null {
  if (draw === null) {
    return null;
  }
  const d = Math.round(draw);
  if (!compact && limit !== null) {
    return `${d}/${Math.round(limit)}W`;
  }
  return `${d}W`;
}

function powerTooltip(draw: number | null, limit: number | null): string {
  if (draw === null) {
    return "";
  }
  const base = t("monitor.gpuPowerTitle");
  if (limit !== null) {
    return `${base}: ${Math.round(draw)}W / ${Math.round(limit)}W`;
  }
  return `${base}: ${Math.round(draw)}W`;
}

const memSparkline = computed(() =>
  buildSparklineGeometry(
    (props.history ?? []).map((p) => p.memPercent),
    SPARK_W,
    SPARK_H,
    { fixedMax: 100 },
  ),
);

const netSparkPeak = computed(() => {
  const vals = (props.history ?? []).flatMap((p) => [
    p.netRxBps ?? 0,
    p.netTxBps ?? 0,
  ]);
  return Math.max(1024, ...vals);
});

const netRxSparkline = computed(() =>
  buildSparklineGeometry(
    (props.history ?? []).map((p) => p.netRxBps),
    SPARK_W,
    SPARK_H,
    { fixedMax: netSparkPeak.value },
  ),
);

const netTxSparkline = computed(() =>
  buildSparklineGeometry(
    (props.history ?? []).map((p) => p.netTxBps),
    SPARK_W,
    SPARK_H,
    { fixedMax: netSparkPeak.value },
  ),
);

const filteredContainers = computed(() => {
  const list = props.telemetry?.containers ?? [];
  const q = containerFilter.value.trim().toLowerCase();
  if (!q) {
    return list;
  }
  return list.filter(
    (c) =>
      c.name.toLowerCase().includes(q) ||
      c.image.toLowerCase().includes(q) ||
      c.status.toLowerCase().includes(q),
  );
});

function inspectContainerLogs(container: ContainerInfo) {
  emit("fillCommand", `docker logs -f --tail 100 ${quoteShellPath(container.name, "none")}`);
}

function inspectContainerShell(container: ContainerInfo) {
  emit("fillCommand", `docker exec -it ${quoteShellPath(container.name, "none")} sh`);
}

async function copyHostAddress() {
  const ip = props.hostAddress?.trim();
  if (!ip) {
    return;
  }
  try {
    await navigator.clipboard.writeText(ip);
  } catch {
    const ta = document.createElement("textarea");
    ta.value = ip;
    ta.style.position = "fixed";
    ta.style.opacity = "0";
    document.body.appendChild(ta);
    ta.select();
    document.execCommand("copy");
    document.body.removeChild(ta);
  }
  copiedIp.value = true;
  if (copiedTimer) {
    clearTimeout(copiedTimer);
  }
  copiedTimer = setTimeout(() => {
    copiedIp.value = false;
  }, 1500);
}

onBeforeUnmount(() => {
  if (copiedTimer) {
    clearTimeout(copiedTimer);
  }
});

const filteredServices = computed(() => {
  const list = props.telemetry?.services ?? [];
  const q = serviceFilter.value.trim().toLowerCase();
  if (!q) {
    return list;
  }
  return list.filter(
    (s) =>
      s.name.toLowerCase().includes(q) ||
      s.description.toLowerCase().includes(q) ||
      (s.user ?? "").toLowerCase().includes(q),
  );
});

function formatBytes(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KiB`;
  }
  if (bytes < 1024 * 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(1)} MiB`;
  }
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GiB`;
}

function formatRate(bps: number | null): string {
  if (bps === null) {
    return t("monitor.sampling");
  }
  if (bps < 1024) {
    return `${bps} B/s`;
  }
  if (bps < 1024 * 1024) {
    return `${(bps / 1024).toFixed(1)} KB/s`;
  }
  return `${(bps / (1024 * 1024)).toFixed(2)} MB/s`;
}

function formatUptime(secs: number): string {
  if (secs < 60) {
    return t("monitor.uptimeSec", { s: secs });
  }
  const days = Math.floor(secs / 86400);
  const hours = Math.floor((secs % 86400) / 3600);
  const mins = Math.floor((secs % 3600) / 60);
  if (days > 0) {
    return t("monitor.uptimeDays", { d: days, h: hours });
  }
  if (hours > 0) {
    return t("monitor.uptimeHours", { h: hours, m: mins });
  }
  return t("monitor.uptimeMins", { m: mins });
}

/* ---------- Presentational helpers (styling only) ---------- */
const loadLabels = computed(() => [
  t("monitor.load1m"),
  t("monitor.load5m"),
  t("monitor.load15m"),
]);

/** Maps a usage percentage to the global `.meter[data-level]` scale. */
function meterLevel(pct: number | null | undefined): "warn" | "danger" | undefined {
  if (pct === null || pct === undefined) {
    return undefined;
  }
  if (pct >= 90) {
    return "danger";
  }
  if (pct >= 70) {
    return "warn";
  }
  return undefined;
}

function meterStyle(pct: number | null | undefined): Record<string, string> {
  const v = Math.min(100, Math.max(0, pct ?? 0));
  return { "--value": `${v}%` };
}

/** 1-minute load relative to core count, as a percentage (for the load meter). */
function loadPercent(t: ServerTelemetry): number {
  if (!t.cpuCores) {
    return 0;
  }
  return Math.min(100, (t.loadAvg[0] / t.cpuCores) * 100);
}

const liveStatus = computed<{ state: string; label: string }>(() => {
  if (props.error) {
    return { state: "error", label: t("monitor.statusError") };
  }
  if (props.paused) {
    return { state: "disconnected", label: t("monitor.statusPaused") };
  }
  if (!props.telemetry) {
    return { state: "connecting", label: t("monitor.statusSampling") };
  }
  return { state: "connected", label: t("monitor.statusLive") };
});

const sampledAtLabel = computed(() => {
  const ms = props.telemetry?.sampledAtMs;
  if (!ms) {
    return "";
  }
  return new Date(ms).toLocaleTimeString(locale.value === "zh-CN" ? "zh-CN" : "en-US", {
    hour12: false,
  });
});
/* ----------------------------------------------------------- */

function sourceBadgeLabel(src: string): string {
  switch (src) {
    case "systemd":
      return t("monitor.srcSystemd");
    case "openrc":
      return t("monitor.srcOpenrc");
    default:
      return t("monitor.srcProcess");
  }
}

function inspectServiceStatus(svc: RunningService) {
  if (svc.source === "systemd") {
    emit("fillCommand", `systemctl status ${svc.name} --no-pager`);
  } else if (svc.source === "openrc") {
    emit("fillCommand", `rc-service ${svc.name} status`);
  } else if (svc.pid !== null) {
    emit("fillCommand", `ps -fp ${svc.pid}`);
  }
}

function inspectServiceLogs(svc: RunningService) {
  if (svc.source === "systemd") {
    emit("fillCommand", `journalctl -u ${svc.name} -n 50 --no-pager`);
  }
}
</script>

<template>
  <div class="monitor-panel">
    <div v-if="!props.connected" class="empty-state monitor-empty">
      <div class="empty-icon"><Unplug /></div>
      <p class="empty-title">{{ t("monitor.disconnectedTitle") }}</p>
      <span class="empty-note">
        {{ t("monitor.disconnectedNote") }}
      </span>
    </div>

    <template v-else>
      <div class="monitor-toolbar">
        <header class="host-card">
          <div class="host-row">
            <span class="host-icon" aria-hidden="true"><Server /></span>
            <div class="host-heading">
              <strong class="host-name" :title="props.telemetry?.hostname || props.hostTitle || ''">
                {{ props.telemetry?.hostname || props.hostTitle }}
              </strong>
              <div v-if="props.hostAddress" class="ip-row">
                <span class="visually-hidden">IP</span>
                <code class="ip-text" :title="props.hostAddress">{{ props.hostAddress }}</code
                ><span v-if="props.hostPort && props.hostPort !== 22" class="port-tag">:{{ props.hostPort }}</span>
                <button
                  type="button"
                  class="btn btn-ghost btn-icon copy-ip-btn"
                  :class="{ copied: copiedIp }"
                  :title="copiedIp ? t('monitor.copied') : t('monitor.copyAddress')"
                  :aria-label="t('monitor.copyAddressAria', { addr: props.hostAddress })"
                  @click="copyHostAddress"
                >
                  <Check v-if="copiedIp" />
                  <Copy v-else />
                </button>
                <span class="visually-hidden" aria-live="polite">{{ copiedIp ? t("monitor.copied") : "" }}</span>
              </div>
            </div>
            <div class="toolbar-ops">
              <button
                type="button"
                class="btn btn-ghost btn-icon btn-sm"
                :aria-pressed="props.paused"
                :title="props.paused ? t('monitor.resumePolling') : t('monitor.pausePolling')"
                :aria-label="props.paused ? t('monitor.resumePolling') : t('monitor.pausePolling')"
                @click="emit('togglePause')"
              >
                <Play v-if="props.paused" />
                <Pause v-else />
              </button>
              <button
                type="button"
                class="btn btn-ghost btn-icon btn-sm"
                :disabled="props.loading"
                :title="t('monitor.refreshNow')"
                :aria-label="t('monitor.refreshNow')"
                @click="emit('refresh')"
              >
                <RefreshCw :class="{ spin: props.loading }" />
              </button>
            </div>
          </div>

          <div class="host-status">
            <span class="live-pill" :data-state="liveStatus.state">
              <span class="status-dot" :data-state="liveStatus.state" aria-hidden="true" />
              {{ liveStatus.label }}
            </span>
            <span v-if="sampledAtLabel" class="sampled-at" :title="t('monitor.sampledAt', { time: sampledAtLabel })">
              {{ sampledAtLabel }}
            </span>
          </div>

          <div v-if="props.telemetry" class="os-meta">
            <span class="os-name" :title="props.telemetry.osName">{{ props.telemetry.osName }}</span>
            <span class="os-detail">
              <span class="os-chip">{{ t("monitor.cores", { count: props.telemetry.cpuCores }) }}</span>
              <span v-if="props.telemetry.arch" class="os-chip">{{ props.telemetry.arch }}</span>
              <span class="os-chip" :title="t('monitor.uptimeTitle')">
                <Clock aria-hidden="true" />{{ t("monitor.uptimeLabel", { duration: formatUptime(props.telemetry.uptimeSecs) }) }}
              </span>
            </span>
          </div>
        </header>
      </div>

      <div v-if="props.error" class="callout callout-danger err-box" role="alert">
        <CircleAlert aria-hidden="true" />
        <span class="err-text">{{ t("monitor.errorPrefix", { error: props.error }) }}</span>
      </div>

      <div v-if="!props.telemetry && !props.error" class="empty-state loading-box">
        <div class="empty-icon"><LoaderCircle class="spin" /></div>
        <p>{{ t("monitor.loading") }}</p>
      </div>

      <div v-else-if="props.telemetry" class="metrics-scroll">
        <!-- CPU -->
        <section class="metric-card">
          <div class="metric-head">
            <span class="metric-label">
              <span class="metric-icon" aria-hidden="true"><Cpu /></span>
              CPU
            </span>
            <span class="metric-aside">
              {{ t("monitor.cores", { count: props.telemetry.cpuCores }) }}<template v-if="props.telemetry.arch"> · {{ props.telemetry.arch }}</template>
            </span>
          </div>
          <div class="metric-value-row">
            <strong
              v-if="props.telemetry.cpuPercent !== null"
              class="metric-val"
              :data-level="meterLevel(props.telemetry.cpuPercent)"
            >
              {{ props.telemetry.cpuPercent.toFixed(1) }}<span class="metric-unit">%</span>
            </strong>
            <span v-else class="metric-pending">{{ t("monitor.sampling") }}</span>
          </div>
          <div
            class="meter"
            role="progressbar"
            :aria-label="t('monitor.cpuAria')"
            aria-valuemin="0"
            aria-valuemax="100"
            :aria-valuenow="props.telemetry.cpuPercent ?? 0"
            :data-level="meterLevel(props.telemetry.cpuPercent)"
            :style="meterStyle(props.telemetry.cpuPercent)"
          />
          <svg
            v-if="cpuSparkline"
            class="sparkline"
            :data-level="meterLevel(props.telemetry.cpuPercent)"
            :viewBox="`0 0 ${SPARK_W} ${SPARK_H}`"
            preserveAspectRatio="none"
            aria-hidden="true"
          >
            <path class="spark-area" :d="cpuSparkline.areaPath" />
            <polyline class="spark-line" :points="cpuSparkline.linePoints" />
            <circle
              class="spark-dot"
              :cx="cpuSparkline.lastX"
              :cy="cpuSparkline.lastY"
              r="2.2"
            />
          </svg>
        </section>

        <!-- GPU -->
        <section v-if="gpus.length > 0" class="metric-card">
          <div class="metric-head">
            <span class="metric-label">
              <span class="metric-icon" aria-hidden="true"><Gpu /></span>
              GPU
            </span>
            <span class="gpu-head-right">
              <span
                class="metric-aside"
                :title="gpus.length === 1 ? gpus[0].name : t('monitor.gpuCount', { count: gpus.length })"
              >
                {{
                  gpus.length === 1
                    ? shortGpuName(gpus[0].name)
                    : t("monitor.gpuCount", { count: gpus.length })
                }}
              </span>
              <button
                type="button"
                class="btn btn-ghost btn-icon gpu-inspect-btn"
                :title="t('monitor.fillGpuInspectTitle', { cmd: gpuInspectCmd })"
                :aria-label="t('monitor.fillGpuInspectAria', { cmd: gpuInspectCmd })"
                @click="inspectGpu"
              >
                <SquareTerminal />
              </button>
            </span>
          </div>

          <!-- Single GPU layout -->
          <template v-if="gpus.length === 1">
            <div class="metric-value-row">
              <strong
                v-if="gpus[0].utilizationPercent !== null"
                class="metric-val"
                :data-level="meterLevel(gpus[0].utilizationPercent)"
              >
                {{ formatPercentCompact(gpus[0].utilizationPercent) }}<span class="metric-unit">%</span>
              </strong>
              <span v-else class="metric-pending">—</span>
              <span
                v-if="gpus[0].tempCelsius !== null || gpus[0].powerDrawWatts !== null"
                class="gpu-chips"
              >
                <span
                  v-if="gpus[0].tempCelsius !== null"
                  class="gpu-chip"
                  :data-level="tempLevel(gpus[0].tempCelsius)"
                  :title="t('monitor.gpuTempTitle')"
                >
                  <Thermometer aria-hidden="true" />{{ Math.round(gpus[0].tempCelsius) }}°C
                </span>
                <span
                  v-if="gpus[0].powerDrawWatts !== null"
                  class="gpu-chip"
                  :title="powerTooltip(gpus[0].powerDrawWatts, gpus[0].powerLimitWatts)"
                >
                  <Zap aria-hidden="true" />{{ formatPower(gpus[0].powerDrawWatts, gpus[0].powerLimitWatts) }}
                </span>
              </span>
            </div>
            <div
              v-if="gpus[0].utilizationPercent !== null"
              class="meter"
              role="progressbar"
              :aria-label="t('monitor.gpuUtilAria', { index: gpus[0].index })"
              aria-valuemin="0"
              aria-valuemax="100"
              :aria-valuenow="gpus[0].utilizationPercent"
              :data-level="meterLevel(gpus[0].utilizationPercent)"
              :style="meterStyle(gpus[0].utilizationPercent)"
            />
            <svg
              v-if="gpuSparkline"
              class="sparkline"
              :data-level="meterLevel(gpus[0].utilizationPercent)"
              :viewBox="`0 0 ${SPARK_W} ${SPARK_H}`"
              preserveAspectRatio="none"
              aria-hidden="true"
            >
              <path class="spark-area" :d="gpuSparkline.areaPath" />
              <polyline class="spark-line" :points="gpuSparkline.linePoints" />
              <circle
                class="spark-dot"
                :cx="gpuSparkline.lastX"
                :cy="gpuSparkline.lastY"
                r="2.2"
              />
            </svg>
            <template v-if="gpus[0].memTotalBytes !== null && gpus[0].memUsedBytes !== null">
              <div class="sub-row swap-row">
                <span class="sub-label">{{ t("monitor.gpuVram") }}</span>
                <span class="sub-val">
                  {{ formatBytes(gpus[0].memUsedBytes) }} /
                  {{ formatBytes(gpus[0].memTotalBytes) }}
                </span>
                <span class="sub-pct" :data-level="meterLevel(gpus[0].memPercent)">
                  {{ (gpus[0].memPercent ?? 0).toFixed(0) }}%
                </span>
              </div>
              <div
                class="meter meter-thin"
                role="progressbar"
                :aria-label="t('monitor.gpuVramAria', { index: gpus[0].index })"
                aria-valuemin="0"
                aria-valuemax="100"
                :aria-valuenow="gpus[0].memPercent ?? 0"
                :data-level="meterLevel(gpus[0].memPercent)"
                :style="meterStyle(gpus[0].memPercent)"
              />
            </template>
          </template>

          <!-- Multi-GPU layout -->
          <template v-else>
            <div v-if="avgGpuPercent !== null || gpuTotalVram" class="metric-value-row">
              <strong
                v-if="avgGpuPercent !== null"
                class="metric-val"
                :data-level="meterLevel(avgGpuPercent)"
              >
                {{ formatPercentCompact(avgGpuPercent) }}<span class="metric-unit">%</span>
              </strong>
              <span v-if="gpuTotalVram" class="metric-detail">
                {{ formatBytes(gpuTotalVram.used) }} / {{ formatBytes(gpuTotalVram.total) }}
              </span>
            </div>
            <svg
              v-if="gpuSparkline"
              class="sparkline"
              :data-level="meterLevel(avgGpuPercent)"
              :viewBox="`0 0 ${SPARK_W} ${SPARK_H}`"
              preserveAspectRatio="none"
              aria-hidden="true"
            >
              <path class="spark-area" :d="gpuSparkline.areaPath" />
              <polyline class="spark-line" :points="gpuSparkline.linePoints" />
              <circle
                class="spark-dot"
                :cx="gpuSparkline.lastX"
                :cy="gpuSparkline.lastY"
                r="2.2"
              />
            </svg>
            <div v-for="gpu in gpus" :key="gpu.index" class="gpu-row">
              <div class="gpu-row-head">
                <span class="gpu-row-name" :title="`#${gpu.index} ${gpu.name}`">
                  <span class="gpu-idx">#{{ gpu.index }}</span> {{ shortGpuName(gpu.name) }}
                </span>
                <span
                  v-if="gpu.tempCelsius !== null || gpu.powerDrawWatts !== null"
                  class="gpu-chips"
                >
                  <span
                    v-if="gpu.tempCelsius !== null"
                    class="gpu-chip"
                    :data-level="tempLevel(gpu.tempCelsius)"
                    :title="t('monitor.gpuTempTitle')"
                  >
                    {{ Math.round(gpu.tempCelsius) }}°C
                  </span>
                  <span
                    v-if="gpu.powerDrawWatts !== null"
                    class="gpu-chip"
                    :title="powerTooltip(gpu.powerDrawWatts, gpu.powerLimitWatts)"
                  >
                    {{ formatPower(gpu.powerDrawWatts, gpu.powerLimitWatts, true) }}
                  </span>
                </span>
              </div>
              <template v-if="gpu.utilizationPercent !== null">
                <div class="sub-row">
                  <span class="sub-label">{{ t("monitor.gpuCore") }}</span>
                  <span class="sub-pct" :data-level="meterLevel(gpu.utilizationPercent)">
                    {{ gpu.utilizationPercent.toFixed(0) }}%
                  </span>
                </div>
                <div
                  class="meter meter-thin"
                  role="progressbar"
                  :aria-label="t('monitor.gpuUtilAria', { index: gpu.index })"
                  aria-valuemin="0"
                  aria-valuemax="100"
                  :aria-valuenow="gpu.utilizationPercent"
                  :data-level="meterLevel(gpu.utilizationPercent)"
                  :style="meterStyle(gpu.utilizationPercent)"
                />
              </template>
              <template v-if="gpu.memTotalBytes !== null && gpu.memUsedBytes !== null">
                <div class="sub-row">
                  <span class="sub-label">{{ t("monitor.gpuVram") }}</span>
                  <span class="sub-val">
                    {{ formatBytes(gpu.memUsedBytes) }} / {{ formatBytes(gpu.memTotalBytes) }}
                  </span>
                  <span class="sub-pct" :data-level="meterLevel(gpu.memPercent)">
                    {{ (gpu.memPercent ?? 0).toFixed(0) }}%
                  </span>
                </div>
                <div
                  class="meter meter-thin"
                  role="progressbar"
                  :aria-label="t('monitor.gpuVramAria', { index: gpu.index })"
                  aria-valuemin="0"
                  aria-valuemax="100"
                  :aria-valuenow="gpu.memPercent ?? 0"
                  :data-level="meterLevel(gpu.memPercent)"
                  :style="meterStyle(gpu.memPercent)"
                />
              </template>
            </div>
          </template>
        </section>

        <!-- Memory & Swap -->
        <section class="metric-card">
          <div class="metric-head">
            <span class="metric-label">
              <span class="metric-icon" aria-hidden="true"><MemoryStick /></span>
              {{ t("monitor.memory") }}
            </span>
          </div>
          <div class="metric-value-row">
            <strong class="metric-val" :data-level="meterLevel(props.telemetry.memPercent)">
              {{ props.telemetry.memPercent.toFixed(1) }}<span class="metric-unit">%</span>
            </strong>
            <span class="metric-detail">
              {{ formatBytes(props.telemetry.memUsedBytes) }} /
              {{ formatBytes(props.telemetry.memTotalBytes) }}
            </span>
          </div>
          <div
            class="meter"
            role="progressbar"
            :aria-label="t('monitor.memoryAria')"
            aria-valuemin="0"
            aria-valuemax="100"
            :aria-valuenow="props.telemetry.memPercent"
            :data-level="meterLevel(props.telemetry.memPercent)"
            :style="meterStyle(props.telemetry.memPercent)"
          />
          <svg
            v-if="memSparkline"
            class="sparkline"
            :data-level="meterLevel(props.telemetry.memPercent)"
            :viewBox="`0 0 ${SPARK_W} ${SPARK_H}`"
            preserveAspectRatio="none"
            aria-hidden="true"
          >
            <path class="spark-area" :d="memSparkline.areaPath" />
            <polyline class="spark-line" :points="memSparkline.linePoints" />
            <circle
              class="spark-dot"
              :cx="memSparkline.lastX"
              :cy="memSparkline.lastY"
              r="2.2"
            />
          </svg>
          <template v-if="props.telemetry.swapTotalBytes > 0">
            <div class="sub-row swap-row">
              <span class="sub-label">Swap</span>
              <span class="sub-val">
                {{ formatBytes(props.telemetry.swapUsedBytes) }} /
                {{ formatBytes(props.telemetry.swapTotalBytes) }}
              </span>
              <span class="sub-pct" :data-level="meterLevel(props.telemetry.swapPercent)">
                {{ props.telemetry.swapPercent.toFixed(0) }}%
              </span>
            </div>
            <div
              class="meter meter-thin"
              role="progressbar"
              :aria-label="t('monitor.swapAria')"
              aria-valuemin="0"
              aria-valuemax="100"
              :aria-valuenow="props.telemetry.swapPercent"
              :data-level="meterLevel(props.telemetry.swapPercent)"
              :style="meterStyle(props.telemetry.swapPercent)"
            />
          </template>
        </section>

        <!-- Disks -->
        <section v-if="props.telemetry.disks.length > 0" class="metric-card">
          <div class="metric-head">
            <span class="metric-label">
              <span class="metric-icon" aria-hidden="true"><HardDrive /></span>
              {{ t("monitor.disk") }}
            </span>
            <span class="metric-aside">{{ t("monitor.mounts", { count: props.telemetry.disks.length }) }}</span>
          </div>
          <div
            v-for="disk in props.telemetry.disks"
            :key="disk.mount"
            class="disk-row"
          >
            <div class="sub-row">
              <code class="mount-path" :title="disk.filesystem">{{ disk.mount }}</code>
              <span class="sub-pct" :data-level="meterLevel(disk.usedPercent)">
                {{ disk.usedPercent.toFixed(0) }}%
              </span>
            </div>
            <div
              class="meter meter-thin"
              role="progressbar"
              :aria-label="t('monitor.diskAria', { mount: disk.mount })"
              aria-valuemin="0"
              aria-valuemax="100"
              :aria-valuenow="disk.usedPercent"
              :data-level="meterLevel(disk.usedPercent)"
              :style="meterStyle(disk.usedPercent)"
            />
            <span class="disk-size">
              {{ formatBytes(disk.usedBytes) }} / {{ formatBytes(disk.totalBytes) }}
            </span>
          </div>
        </section>

        <!-- Network -->
        <section class="metric-card">
          <div class="metric-head">
            <span class="metric-label">
              <span class="metric-icon" aria-hidden="true"><Network /></span>
              {{ t("monitor.network") }}
            </span>
          </div>
          <div class="cell-grid cell-grid-2">
            <div class="cell">
              <span class="cell-label"><ArrowDown class="rx" aria-hidden="true" />{{ t("monitor.rx") }}</span>
              <strong class="cell-val">{{ formatRate(props.telemetry.netRxBps) }}</strong>
            </div>
            <div class="cell">
              <span class="cell-label"><ArrowUp class="tx" aria-hidden="true" />{{ t("monitor.tx") }}</span>
              <strong class="cell-val">{{ formatRate(props.telemetry.netTxBps) }}</strong>
            </div>
          </div>
          <svg
            v-if="netRxSparkline || netTxSparkline"
            class="sparkline sparkline-net"
            :viewBox="`0 0 ${SPARK_W} ${SPARK_H}`"
            preserveAspectRatio="none"
            aria-hidden="true"
          >
            <template v-if="netRxSparkline">
              <path class="spark-area is-rx" :d="netRxSparkline.areaPath" />
              <polyline class="spark-line is-rx" :points="netRxSparkline.linePoints" />
            </template>
            <template v-if="netTxSparkline">
              <polyline class="spark-line is-tx" :points="netTxSparkline.linePoints" />
            </template>
          </svg>
        </section>

        <!-- Load average -->
        <section class="metric-card">
          <div class="metric-head">
            <span class="metric-label">
              <span class="metric-icon" aria-hidden="true"><Gauge /></span>
              {{ t("monitor.load") }}
            </span>
            <span class="metric-aside">{{ t("monitor.cores", { count: props.telemetry.cpuCores }) }}</span>
          </div>
          <div class="cell-grid cell-grid-3">
            <div v-for="(v, i) in props.telemetry.loadAvg" :key="i" class="cell">
              <span class="cell-label">{{ loadLabels[i] }}</span>
              <strong class="cell-val">{{ v.toFixed(2) }}</strong>
            </div>
          </div>
          <div
            class="meter meter-thin"
            role="progressbar"
            :aria-label="t('monitor.loadAria')"
            aria-valuemin="0"
            aria-valuemax="100"
            :aria-valuenow="loadPercent(props.telemetry)"
            :data-level="meterLevel(loadPercent(props.telemetry))"
            :style="meterStyle(loadPercent(props.telemetry))"
          />
        </section>

        <!-- Running Docker Containers -->
        <section
          v-if="(props.telemetry.containers?.length ?? 0) > 0"
          class="metric-card services-card"
        >
          <div class="metric-head">
            <span class="metric-label">
              <span class="metric-icon" aria-hidden="true"><Container /></span>
              {{ t("monitor.dockerTitle") }}
            </span>
            <span class="badge badge-accent badge-pill svc-count">
              {{ t("monitor.runningCount", { count: props.telemetry.containers.length }) }}
            </span>
          </div>

          <div
            v-if="props.telemetry.containers.length > 4"
            class="svc-search input-icon-wrap"
          >
            <Search aria-hidden="true" />
            <label for="sidebar-docker-filter" class="visually-hidden">{{ t("monitor.filterContainersLabel") }}</label>
            <input
              id="sidebar-docker-filter"
              v-model="containerFilter"
              type="search"
              :placeholder="t('monitor.filterContainersPlaceholder')"
              autocorrect="off"
              autocapitalize="none"
              spellcheck="false"
            />
          </div>

          <ul v-if="filteredContainers.length > 0" class="svc-list">
            <li
              v-for="ctr in filteredContainers"
              :key="ctr.id"
              class="svc-item"
            >
              <span class="status-dot svc-dot" data-state="connected" aria-hidden="true" />
              <div class="svc-main">
                <div class="svc-top">
                  <strong class="svc-name" :title="`${ctr.name} (${ctr.image})`">{{ ctr.name }}</strong>
                  <span class="badge svc-state" :title="ctr.status">{{ ctr.status }}</span>
                </div>
                <span class="svc-desc mono" :title="ctr.ports ? `${ctr.image} · ${ctr.ports}` : ctr.image">
                  {{ ctr.image }}<template v-if="ctr.ports"> · {{ ctr.ports }}</template>
                </span>
              </div>
              <div class="svc-ops">
                <button
                  type="button"
                  class="btn btn-ghost btn-icon btn-sm"
                  :title="t('monitor.fillContainerLogsTitle', { name: ctr.name })"
                  :aria-label="t('monitor.fillContainerLogsAria', { name: ctr.name })"
                  @click="inspectContainerLogs(ctr)"
                >
                  <ScrollText />
                </button>
                <button
                  type="button"
                  class="btn btn-ghost btn-icon btn-sm"
                  :title="t('monitor.fillContainerShellTitle', { name: ctr.name })"
                  :aria-label="t('monitor.fillContainerShellAria', { name: ctr.name })"
                  @click="inspectContainerShell(ctr)"
                >
                  <SquareTerminal />
                </button>
              </div>
            </li>
          </ul>
          <p v-else class="svc-empty">{{ t("monitor.noMatchingContainers") }}</p>
        </section>

        <!-- Running Background Services -->
        <section class="metric-card services-card">
          <div class="metric-head">
            <span class="metric-label">
              <span class="metric-icon" aria-hidden="true"><Layers /></span>
              {{ sourceBadgeLabel(props.telemetry.serviceSource) }}
            </span>
            <span class="badge badge-success badge-pill svc-count">
              {{ t("monitor.runningCount", { count: props.telemetry.services.length }) }}
            </span>
          </div>

          <div class="svc-search input-icon-wrap">
            <Search aria-hidden="true" />
            <label for="sidebar-svc-filter" class="visually-hidden">{{ t("monitor.filterServicesLabel") }}</label>
            <input
              id="sidebar-svc-filter"
              v-model="serviceFilter"
              type="search"
              :placeholder="t('monitor.filterServicesPlaceholder')"
              autocorrect="off"
              autocapitalize="none"
              spellcheck="false"
            />
          </div>

          <ul v-if="filteredServices.length > 0" class="svc-list">
            <li
              v-for="svc in filteredServices"
              :key="`${svc.source}-${svc.name}-${svc.pid ?? ''}`"
              class="svc-item"
            >
              <span class="status-dot svc-dot" data-state="connected" aria-hidden="true" />
              <div class="svc-main">
                <div class="svc-top">
                  <strong class="svc-name" :title="svc.description">{{ svc.name }}</strong>
                  <span v-if="svc.pid !== null" class="svc-pid">PID {{ svc.pid }}</span>
                  <span v-else class="badge svc-state">{{ svc.state }}</span>
                </div>
                <span class="svc-desc" :title="svc.description">
                  <template v-if="svc.cpuPercent !== null && svc.memPercent !== null">
                    CPU {{ svc.cpuPercent.toFixed(1) }}% · MEM {{ svc.memPercent.toFixed(1) }}%
                    <template v-if="svc.user"> · {{ svc.user }}</template>
                  </template>
                  <template v-else>
                    {{ svc.description }}
                  </template>
                </span>
              </div>
              <div class="svc-ops">
                <button
                  type="button"
                  class="btn btn-ghost btn-icon btn-sm"
                  :title="t('monitor.fillServiceStatusTitle', { name: svc.name })"
                  :aria-label="t('monitor.fillServiceStatusAria', { name: svc.name })"
                  @click="inspectServiceStatus(svc)"
                >
                  <Info v-if="svc.source === 'process'" />
                  <Activity v-else />
                </button>
                <button
                  v-if="svc.source === 'systemd'"
                  type="button"
                  class="btn btn-ghost btn-icon btn-sm"
                  :title="t('monitor.fillServiceLogsTitle', { name: svc.name })"
                  :aria-label="t('monitor.fillServiceLogsAria', { name: svc.name })"
                  @click="inspectServiceLogs(svc)"
                >
                  <ScrollText />
                </button>
              </div>
            </li>
          </ul>
          <p v-else class="svc-empty">{{ t("monitor.noMatchingServices") }}</p>
        </section>
      </div>
    </template>
  </div>
</template>

<style scoped>
.monitor-panel {
  flex: 1 1 auto;
  min-height: 0;
  min-width: 0;
  display: flex;
  flex-direction: column;
  overflow-x: hidden;
}

/* ---------- Live sparklines ---------- */
.sparkline {
  display: block;
  width: 100%;
  height: 28px;
  margin-top: 6px;
  overflow: visible;
  --spark-stroke: var(--accent);
}

.sparkline[data-level="warn"] {
  --spark-stroke: var(--warn);
}

.sparkline[data-level="danger"] {
  --spark-stroke: var(--danger);
}

.spark-area {
  fill: color-mix(in srgb, var(--spark-stroke) 16%, transparent);
}

.spark-line {
  fill: none;
  stroke: var(--spark-stroke);
  stroke-width: 1.6;
  stroke-linejoin: round;
  stroke-linecap: round;
  vector-effect: non-scaling-stroke;
}

.spark-dot {
  fill: var(--spark-stroke);
}

.spark-area.is-rx {
  fill: color-mix(in srgb, var(--success) 14%, transparent);
}

.spark-line.is-rx {
  stroke: var(--success);
}

.spark-line.is-tx {
  stroke: var(--info);
  stroke-dasharray: 3 2;
}

/* ---------- Empty / loading ---------- */
.monitor-empty,
.loading-box {
  padding: 32px 16px;
}

.empty-title {
  color: var(--text-primary);
  font-weight: 600;
  font-size: var(--fs-md);
}

.empty-note {
  max-width: 240px;
  font-size: var(--fs-xs);
  line-height: 1.55;
  color: var(--text-faint);
}

.loading-box p {
  font-size: var(--fs-sm);
}

.loading-box .empty-icon {
  color: var(--accent);
}

/* ---------- Host header card ---------- */
.monitor-toolbar {
  flex: none;
  padding: 10px 10px 0;
}

.host-card {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 10px;
  border: 1px solid var(--border-color);
  border-radius: var(--radius-lg);
  background: var(--bg-elevated);
  box-shadow: var(--shadow-inset-hi);
  min-width: 0;
}

.host-row {
  display: flex;
  align-items: flex-start;
  gap: 9px;
  min-width: 0;
}

.host-icon {
  display: grid;
  place-items: center;
  width: 30px;
  height: 30px;
  flex: none;
  border-radius: var(--radius-md);
  background: var(--accent-soft);
  color: var(--accent);
}

.host-icon > svg {
  width: 16px;
  height: 16px;
}

.host-heading {
  flex: 1 1 auto;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.host-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--fs-md);
  font-weight: 600;
  line-height: 1.35;
  color: var(--text-primary);
}

.ip-row {
  display: flex;
  align-items: center;
  min-width: 0;
  height: 18px;
}

.ip-text,
.port-tag {
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  font-variant-numeric: tabular-nums;
  line-height: 1;
}

.ip-text {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-muted);
  user-select: text;
}

.port-tag {
  flex: none;
  color: var(--text-faint);
}

.copy-ip-btn {
  flex: none;
  width: 20px;
  height: 20px;
  margin-inline-start: 4px;
  border-radius: var(--radius-xs);
}

.copy-ip-btn > svg {
  width: 12px;
  height: 12px;
}

.copy-ip-btn.copied {
  color: var(--success);
}

.toolbar-ops {
  display: flex;
  gap: 2px;
  flex: none;
  margin: -2px -4px 0 0;
}

.host-status {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding-top: 8px;
  border-top: 1px solid var(--border-subtle);
}

.live-pill {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  font-size: var(--fs-xs);
  font-weight: 600;
  color: var(--text-secondary);
}

.live-pill[data-state="connected"] {
  color: var(--success);
}

.live-pill[data-state="error"] {
  color: var(--danger);
}

.live-pill .status-dot {
  width: 7px;
  height: 7px;
}

.sampled-at {
  font-family: var(--font-mono);
  font-size: var(--fs-2xs);
  font-variant-numeric: tabular-nums;
  color: var(--text-faint);
}

.os-meta {
  display: flex;
  flex-direction: column;
  gap: 5px;
  min-width: 0;
}

.os-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--fs-xs);
  color: var(--text-muted);
}

.os-detail {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

.os-chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 18px;
  padding: 0 6px;
  border-radius: var(--radius-xs);
  background: var(--bg-hover);
  color: var(--text-muted);
  font-family: var(--font-mono);
  font-size: var(--fs-2xs);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.os-chip > svg {
  width: 11px;
  height: 11px;
  color: var(--text-faint);
}

/* ---------- Error ---------- */
.err-box {
  flex: none;
  margin: 8px 10px 0;
  font-size: var(--fs-xs);
}

.err-text {
  min-width: 0;
  overflow-wrap: anywhere;
}

/* ---------- Metrics ---------- */
.metrics-scroll {
  flex: 1 1 auto;
  min-height: 0;
  overflow-x: hidden;
  overflow-y: auto;
  padding: 8px 10px 12px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.metric-card {
  display: flex;
  flex-direction: column;
  gap: 8px;
  min-width: 0;
  padding: 10px;
  border: 1px solid var(--border-color);
  border-radius: var(--radius-lg);
  background: var(--bg-elevated);
}

.metric-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  min-width: 0;
}

.metric-label {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  min-width: 0;
  font-size: var(--fs-sm);
  font-weight: 600;
  color: var(--text-secondary);
  white-space: nowrap;
}

.metric-icon {
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  flex: none;
  border-radius: var(--radius-sm);
  background: var(--bg-hover);
  color: var(--text-muted);
}

.metric-icon > svg {
  width: 13px;
  height: 13px;
}

.metric-aside {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-family: var(--font-mono);
  font-size: var(--fs-2xs);
  font-variant-numeric: tabular-nums;
  color: var(--text-faint);
}

.metric-value-row {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 2px 8px;
  min-width: 0;
}

.metric-val {
  font-family: var(--font-mono);
  font-size: var(--fs-2xl);
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  letter-spacing: -0.02em;
  line-height: 1.1;
  color: var(--text-primary);
}

.metric-unit {
  margin-inline-start: 1px;
  font-size: var(--fs-sm);
  font-weight: 500;
  color: var(--text-faint);
}

.metric-val[data-level="warn"],
.sub-pct[data-level="warn"] {
  color: var(--warn);
}

.metric-val[data-level="danger"],
.sub-pct[data-level="danger"] {
  color: var(--danger);
}

.metric-pending {
  font-size: var(--fs-sm);
  color: var(--text-faint);
  line-height: 22px;
}

.metric-detail {
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  font-variant-numeric: tabular-nums;
  color: var(--text-muted);
  white-space: nowrap;
}

.meter-thin {
  height: 4px;
}

.sub-row {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  font-family: var(--font-mono);
  font-size: var(--fs-xs);
  font-variant-numeric: tabular-nums;
}

.swap-row {
  padding-top: 8px;
  border-top: 1px solid var(--border-subtle);
}

.sub-label {
  flex: none;
  font-family: var(--font-sans);
  font-weight: 600;
  color: var(--text-muted);
}

.sub-val {
  flex: 1 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-faint);
  text-align: end;
}

.sub-pct {
  flex: none;
  margin-inline-start: auto;
  font-weight: 600;
  color: var(--text-secondary);
}

.disk-row {
  display: flex;
  flex-direction: column;
  gap: 5px;
  min-width: 0;
}

.disk-row + .disk-row {
  padding-top: 8px;
  border-top: 1px solid var(--border-subtle);
}

.mount-path {
  flex: 1 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--text-primary);
  font-weight: 500;
}

.disk-size {
  font-family: var(--font-mono);
  font-size: var(--fs-2xs);
  font-variant-numeric: tabular-nums;
  color: var(--text-faint);
}

/* ---------- GPU ---------- */
.gpu-head-right {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
  max-width: 72%;
}

.gpu-inspect-btn {
  flex: none;
  width: 20px;
  height: 20px;
  border-radius: var(--radius-xs);
  color: var(--text-faint);
}

.gpu-inspect-btn:hover {
  color: var(--accent);
}

.gpu-inspect-btn > svg {
  width: 12px;
  height: 12px;
}

.gpu-chips {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  flex: none;
}

.gpu-chip {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  height: 18px;
  padding: 0 5px;
  border-radius: var(--radius-xs);
  background: var(--bg-hover);
  color: var(--text-muted);
  font-family: var(--font-mono);
  font-size: var(--fs-2xs);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.gpu-chip > svg {
  width: 10px;
  height: 10px;
  color: var(--text-faint);
}

.gpu-chip[data-level="warn"] {
  color: var(--warn);
}

.gpu-chip[data-level="warn"] > svg {
  color: var(--warn);
}

.gpu-chip[data-level="danger"] {
  color: var(--danger);
}

.gpu-chip[data-level="danger"] > svg {
  color: var(--danger);
}

.gpu-row {
  display: flex;
  flex-direction: column;
  gap: 5px;
  min-width: 0;
  padding-top: 8px;
  border-top: 1px solid var(--border-subtle);
}

.gpu-row-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  min-width: 0;
}

.gpu-row-name {
  flex: 1 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--fs-xs);
  font-weight: 500;
  color: var(--text-primary);
}

.gpu-idx {
  font-family: var(--font-mono);
  font-weight: 600;
  color: var(--text-faint);
}

.cell-grid {
  display: grid;
  gap: 6px;
  min-width: 0;
}

.cell-grid-2 {
  grid-template-columns: repeat(2, minmax(0, 1fr));
}

.cell-grid-3 {
  grid-template-columns: repeat(3, minmax(0, 1fr));
}

.cell {
  display: flex;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
  padding: 7px 8px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-md);
  background: var(--bg-sunken);
}

.cell-label {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: var(--fs-2xs);
  color: var(--text-faint);
  white-space: nowrap;
}

.cell-label > svg {
  width: 12px;
  height: 12px;
}

.cell-label > .rx {
  color: var(--success);
}

.cell-label > .tx {
  color: var(--accent);
}

.cell-val {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-family: var(--font-mono);
  font-size: var(--fs-md);
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  color: var(--text-primary);
}

/* ---------- Services ---------- */
.services-card {
  --svc-row-hover: color-mix(in srgb, var(--text-primary) 5%, var(--bg-elevated));
  padding-bottom: 6px;
}

.svc-count {
  font-variant-numeric: tabular-nums;
}

.svc-list {
  list-style: none;
  margin: 0 -6px;
  padding: 0;
  display: flex;
  flex-direction: column;
}

.svc-item {
  position: relative;
  display: flex;
  align-items: flex-start;
  gap: 8px;
  min-width: 0;
  padding: 6px;
  border-radius: var(--radius-md);
  transition: background-color var(--dur-fast) var(--ease-out);
}

.svc-item + .svc-item::before {
  content: "";
  position: absolute;
  inset: 0 6px auto;
  height: 1px;
  background: var(--border-subtle);
}

.svc-item:hover,
.svc-item:focus-within {
  background: var(--svc-row-hover);
}

.svc-item:hover::before,
.svc-item:focus-within::before,
.svc-item:hover + .svc-item::before,
.svc-item:focus-within + .svc-item::before {
  opacity: 0;
}

.status-dot.svc-dot {
  width: 6px;
  height: 6px;
  margin-top: 6px;
  box-shadow: none;
}

.svc-main {
  flex: 1 1 auto;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.svc-top {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.svc-name {
  flex: 1 1 auto;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-family: var(--font-mono);
  font-size: var(--fs-sm);
  font-weight: 500;
  color: var(--text-primary);
}

.svc-pid {
  flex: none;
  font-family: var(--font-mono);
  font-size: var(--fs-2xs);
  font-variant-numeric: tabular-nums;
  color: var(--text-faint);
}

.svc-state {
  font-family: var(--font-mono);
  font-weight: 500;
}

.svc-desc {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--fs-2xs);
  font-variant-numeric: tabular-nums;
  color: var(--text-faint);
}

/* Hover-revealed row actions, overlaid on the right edge */
.svc-ops {
  position: absolute;
  inset-block: 0;
  inset-inline-end: 0;
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 0 4px 0 18px;
  border-radius: 0 var(--radius-md) var(--radius-md) 0;
  background: linear-gradient(to right, transparent, var(--svc-row-hover) 14px);
  opacity: 0;
  pointer-events: none;
  transition: opacity var(--dur-fast) var(--ease-out);
}

.svc-item:hover .svc-ops,
.svc-item:focus-within .svc-ops {
  opacity: 1;
  pointer-events: auto;
}

.svc-ops .btn:hover:not(:disabled) {
  color: var(--accent);
}

@media (hover: none) {
  .svc-ops {
    opacity: 1;
    pointer-events: auto;
  }
}

/* Touch screens: actions sit inline at the row end instead of overlaying (and hiding)
   the service name / PID; names may wrap so long unit names stay readable. */
@media (hover: none), (pointer: coarse) {
  .svc-item {
    align-items: center;
  }

  .status-dot.svc-dot {
    align-self: flex-start;
    margin-top: 8px;
  }

  .svc-top {
    flex-wrap: wrap;
    row-gap: 1px;
  }

  .svc-name {
    flex: 1 1 auto;
    white-space: normal;
    overflow-wrap: anywhere;
  }

  .svc-desc {
    white-space: normal;
    overflow-wrap: anywhere;
  }

  .svc-ops {
    position: static;
    flex: none;
    align-self: center;
    padding: 0;
    background: none;
    opacity: 1;
    pointer-events: auto;
  }
}

/* Phones (portrait, or landscape with a short viewport): scroll the host card away with the
   metrics instead of pinning ~150px of it above a small scroll area. */
@media (max-width: 768px), (pointer: coarse) and (max-height: 540px) {
  .monitor-panel {
    overflow-y: auto;
    overscroll-behavior: contain;
  }

  .metrics-scroll {
    flex: none;
    overflow: visible;
  }

  .host-name,
  .os-name {
    white-space: normal;
    overflow-wrap: anywhere;
  }

  .ip-row {
    align-items: flex-start;
    height: auto;
    min-height: 18px;
  }

  .ip-text {
    flex: 0 1 auto;
    white-space: normal;
    overflow-wrap: anywhere;
    line-height: 1.35;
  }

  .copy-ip-btn {
    width: 32px;
    height: 32px;
    margin-top: -7px;
  }

  .gpu-inspect-btn {
    width: 30px;
    height: 30px;
  }

  .mount-path {
    white-space: normal;
    overflow-wrap: anywhere;
  }

  .sub-row {
    align-items: flex-start;
  }
}

@media (max-width: 360px) {
  .cell-grid-3 .cell {
    padding: 6px;
  }

  .cell-grid-3 .cell-val {
    font-size: var(--fs-sm);
  }
}

.svc-empty {
  margin: 4px 0 6px;
  text-align: center;
  font-size: var(--fs-xs);
  color: var(--text-faint);
}
</style>
