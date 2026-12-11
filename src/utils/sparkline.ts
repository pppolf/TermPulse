import type {
  GpuMetrics,
  ServerTelemetry,
  TelemetrySamplePoint,
} from "@/types/session";

export const MAX_TELEMETRY_HISTORY = 30;

/**
 * Computes average GPU core utilization across all reporting GPUs (rounded to 0.1%).
 */
export function averageGpuUtilization(
  gpus: readonly GpuMetrics[] | null | undefined,
): number | null {
  if (!gpus || gpus.length === 0) {
    return null;
  }
  let sum = 0;
  let count = 0;
  for (const gpu of gpus) {
    if (typeof gpu.utilizationPercent === "number" && Number.isFinite(gpu.utilizationPercent)) {
      sum += gpu.utilizationPercent;
      count += 1;
    }
  }
  if (count === 0) {
    return null;
  }
  return Math.round((sum / count) * 10) / 10;
}

export interface SparklineGeometry {
  linePoints: string;
  areaPath: string;
  lastX: number;
  lastY: number;
  maxValue: number;
}

/**
 * Appends a live telemetry snapshot to a bounded ring buffer (default 30 samples).
 */
export function appendTelemetryHistory(
  history: readonly TelemetrySamplePoint[],
  telemetry: ServerTelemetry,
  maxPoints = MAX_TELEMETRY_HISTORY,
): TelemetrySamplePoint[] {
  const nextPoint: TelemetrySamplePoint = {
    sampledAtMs: telemetry.sampledAtMs,
    cpuPercent: telemetry.cpuPercent,
    gpuPercent: averageGpuUtilization(telemetry.gpus),
    memPercent: telemetry.memPercent,
    netRxBps: telemetry.netRxBps,
    netTxBps: telemetry.netTxBps,
  };
  const combined = [...history, nextPoint];
  return combined.length > maxPoints
    ? combined.slice(combined.length - maxPoints)
    : combined;
}

/**
 * Builds crisp SVG polyline & area fill geometry for a numeric series.
 * Returns `null` when fewer than 2 valid data points are present.
 */
export function buildSparklineGeometry(
  rawValues: ReadonlyArray<number | null | undefined>,
  width: number,
  height: number,
  options?: { fixedMax?: number; minCeiling?: number; paddingY?: number },
): SparklineGeometry | null {
  const values = rawValues.filter(
    (v): v is number => typeof v === "number" && Number.isFinite(v) && v >= 0,
  );
  if (values.length < 2 || width <= 0 || height <= 0) {
    return null;
  }

  const padY = options?.paddingY ?? 2;
  const usableH = Math.max(1, height - padY * 2);
  const peak = Math.max(...values);
  const ceiling =
    options?.fixedMax !== undefined && options.fixedMax > 0
      ? options.fixedMax
      : Math.max(peak, options?.minCeiling ?? 1);

  const stepX = width / (values.length - 1);
  const coords: Array<[number, number]> = values.map((v, idx) => {
    const x = Number((idx * stepX).toFixed(2));
    const ratio = Math.min(1, Math.max(0, v / ceiling));
    const y = Number((padY + usableH * (1 - ratio)).toFixed(2));
    return [x, y];
  });

  const linePoints = coords.map(([x, y]) => `${x},${y}`).join(" ");
  const [firstX, firstY] = coords[0];
  const [lastX, lastY] = coords[coords.length - 1];
  const areaPath =
    `M ${firstX},${height} L ${firstX},${firstY} ` +
    coords
      .slice(1)
      .map(([x, y]) => `L ${x},${y}`)
      .join(" ") +
    ` L ${lastX},${height} Z`;

  return {
    linePoints,
    areaPath,
    lastX,
    lastY,
    maxValue: ceiling,
  };
}
