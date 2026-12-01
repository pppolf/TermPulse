import { invoke } from "@tauri-apps/api/core";

export interface HealthStatus {
  appName: string;
  coreVersion: string;
  status: string;
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function fetchHealthStatus(): Promise<HealthStatus> {
  if (!isTauriRuntime()) {
    return {
      appName: "TermPulse",
      coreVersion: "browser-preview",
      status: "ok",
    };
  }
  return invoke<HealthStatus>("ping");
}
