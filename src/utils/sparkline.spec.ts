import { describe, expect, it } from "vitest";
import type { ServerTelemetry } from "@/types/session";
import { appendTelemetryHistory, buildSparklineGeometry } from "./sparkline";

function makeTelemetry(cpuPercent: number, sampledAtMs: number): ServerTelemetry {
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
});
