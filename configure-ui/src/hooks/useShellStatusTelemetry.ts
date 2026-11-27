import { useEffect, useState } from "react";
import * as systemApi from "../api/endpoints/system";
import type { HealthData, ResourceSnapshotData } from "../api/endpoints/system";
import { useDevice } from "./useDevice";
import { useAppMode } from "../store/deviceStatusStore";

const SHELL_TELEMETRY_POLL_MS = 20_000;

export interface ShellTelemetrySnapshot {
  health: HealthData | null;
  resource: ResourceSnapshotData | null;
}

export function formatCompactBytes(bytes: number | undefined): string | null {
  if (bytes == null || !Number.isFinite(bytes) || bytes <= 0) return null;
  if (bytes >= 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }
  return `${Math.round(bytes / 1024)} KB`;
}

/**
 * 顶部状态栏轻量生命体征订阅：仅消费 AlwaysOn 轻量路由 (`/api/health` + `/api/resource`)，
 * 仅在 ready 且启用状态栏遥测、页面前台可见时低频轮询（20s），遵守 ESP 运行态预算。
 */
export function useShellStatusTelemetry(enabled: boolean): ShellTelemetrySnapshot {
  const { baseUrl } = useDevice();
  const appMode = useAppMode();
  const [snapshot, setSnapshot] = useState<ShellTelemetrySnapshot>({
    health: null,
    resource: null,
  });

  const activeUrl = (baseUrl ?? "").trim();
  const canPoll = enabled && appMode === "ready" && Boolean(activeUrl);

  useEffect(() => {
    if (!canPoll) return;
    let cancelled = false;

    const pull = async () => {
      if (typeof document !== "undefined" && document.visibilityState === "hidden") {
        return;
      }
      const [healthRes, resourceRes] = await Promise.all([
        systemApi.getHealth(activeUrl),
        systemApi.getResource(activeUrl),
      ]);
      if (cancelled) return;
      setSnapshot((prev) => ({
        health: healthRes.ok && healthRes.data ? healthRes.data : prev.health,
        resource: resourceRes.ok && resourceRes.data ? resourceRes.data : prev.resource,
      }));
    };

    void pull();
    const timer = globalThis.setInterval(() => {
      void pull();
    }, SHELL_TELEMETRY_POLL_MS);

    return () => {
      cancelled = true;
      globalThis.clearInterval(timer);
    };
  }, [activeUrl, canPoll]);

  if (!canPoll) {
    return { health: null, resource: null };
  }
  return snapshot;
}
