export interface TelemetryPollContext {
  sessionId: string | null;
  sessionState: string | null;
  sidebarVisible: boolean;
  sidebarMode: "hosts" | "monitor";
  documentVisible: boolean;
  paused: boolean;
}

/**
 * Determines whether live SSH `exec` telemetry polling should run right now.
 * Prevents unnecessary SSH channel churn and mobile battery drain whenever the
 * monitor panel is hidden, collapsed, on another mobile tab, or backgrounded.
 */
export function shouldPollServerTelemetry(ctx: TelemetryPollContext): boolean {
  return (
    Boolean(ctx.sessionId) &&
    ctx.sessionState === "connected" &&
    ctx.sidebarVisible &&
    ctx.sidebarMode === "monitor" &&
    ctx.documentVisible &&
    !ctx.paused
  );
}
