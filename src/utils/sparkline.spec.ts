import { describe, expect, it } from "vitest";
import type { GpuMetrics, ServerTelemetry } from "@/types/session";
import {
  appendTelemetryHistory,
  averageGpuUtilization,
  buildSparklineGeometry,
} from "./sparkline";

function makeTelemetry(
  cpuPercent: number,
  sampledAtMs: number,
  gpus: GpuMetrics[] = [],
): ServerTelemetry {
  return {
    hostname: "srv-1",
    osName: "Ubuntu 24.04",
    kernel: "6.8",
    arch: "x86_64",
    cpuCores: 4,
    cpuPercent,
    loadAvg: [0.5, 0.4, 0.3],
    uptimeSecs: 1000,
    memTotalBytes: 8_000_000_000,
    memUsedBytes: 2_000_000_000,
    memPercent: 25,
    swapTotalBytes: 0,
    swapUsedBytes: 0,
    swapPercent: 0,
    disks: [],
    gpus,
    netRxBps: 1024,
    netTxBps: 512,
    serviceSource: "systemd",
    services: [],
    containers: [],
    sampledAtMs,
  };
}

describe("sparkline utilities", () => {
  it("caps telemetry history length as a ring buffer", () => {
    let history = appendTelemetryHistory([], makeTelemetry(10, 1), 3);
    history = appendTelemetryHistory(history, makeTelemetry(20, 2), 3);
    history = appendTelemetryHistory(history, makeTelemetry(30, 3), 3);
    history = appendTelemetryHistory(history, makeTelemetry(40, 4), 3);

    expect(history.map((p) => p.cpuPercent)).toEqual([20, 30, 40]);
  });

  it("returns null with fewer than 2 valid points and builds valid SVG geometry otherwise", () => {
    expect(buildSparklineGeometry([], 120, 28)).toBeNull();
    expect(buildSparklineGeometry([null, 50], 120, 28)).toBeNull();

    const geo = buildSparklineGeometry([0, 50, 100], 100, 24, {
      fixedMax: 100,
      paddingY: 2,
    });
    expect(geo).not.toBeNull();
    expect(geo!.linePoints).toBe("0,22 50,12 100,2");
    expect(geo!.areaPath).toBe("M 0,24 L 0,22 L 50,12 L 100,2 L 100,24 Z");
    expect(geo!.lastX).toBe(100);
    expect(geo!.lastY).toBe(2);
  });

  it("computes average GPU utilization and stores it in telemetry history", () => {
    expect(averageGpuUtilization([])).toBeNull();
    const gpus: GpuMetrics[] = [
      {
        index: 0,
        name: "NVIDIA GeForce RTX 4090",
        vendor: "nvidia",
        utilizationPercent: 80,
        memUsedBytes: 12_000_000_000,
        memTotalBytes: 24_000_000_000,
        memPercent: 50,
        tempCelsius: 65,
        powerDrawWatts: 300,
        powerLimitWatts: 450,
      },
      {
        index: 1,
        name: "NVIDIA GeForce RTX 4090",
        vendor: "nvidia",
        utilizationPercent: 55,
        memUsedBytes: 6_000_000_000,
        memTotalBytes: 24_000_000_000,
        memPercent: 25,
        tempCelsius: 58,
        powerDrawWatts: 210,
        powerLimitWatts: 450,
      },
      {
        index: 2,
        name: "NVIDIA A100",
        vendor: "nvidia",
        utilizationPercent: null,
        memUsedBytes: null,
        memTotalBytes: null,
        memPercent: null,
        tempCelsius: null,
        powerDrawWatts: null,
        powerLimitWatts: null,
      },
    ];
    expect(averageGpuUtilization(gpus)).toBe(67.5);
    const history = appendTelemetryHistory([], makeTelemetry(40, 100, gpus));
    expect(history[0].gpuPercent).toBe(67.5);
  });
});
