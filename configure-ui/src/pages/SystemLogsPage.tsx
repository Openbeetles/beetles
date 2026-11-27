import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import Box from "@mui/material/Box";
import Button from "@mui/material/Button";
import Stack from "@mui/material/Stack";
import Typography from "@mui/material/Typography";
import RefreshRounded from "@mui/icons-material/RefreshRounded";
import TroubleshootRounded from "@mui/icons-material/TroubleshootRounded";
import {
  FormSectionSub,
  InlineAlert,
  PageLoadErrorState,
  PanelStateBlock,
  PanelStateLoading,
  SectionLoadingSkeleton,
  splitPageErrorState,
} from "../components/form";
import { Os3dIcon } from "../components/Os3dIcon";
import { SettingsSection } from "../components/SettingsSection";
import { OS_ICON_DASHBOARD, OS_ICON_NAV } from "../config/osIcons";
import { PAGE_STACK_OUTER_SX } from "../theme/panelStyles";
import { useDeviceApi } from "../hooks/useDeviceApi";
import type {
  DiagnoseItem,
  HealthData,
  MetricsSnapshotData,
} from "../api/endpoints/system";
import { createAsyncState } from "../types/asyncState";
import { buildSystemLogMetricItems, type SystemLogMetricItem } from "./systemLogsPageModel";

function formatMetricValue(item: SystemLogMetricItem): string {
  if (item.id === "last_active_epoch_secs") {
    const secs = Number(item.value);
    if (Number.isFinite(secs) && secs > 0) {
      return new Date(secs * 1000).toLocaleString();
    }
  }
  if (item.id === "llm_last_ms") {
    return `${item.value} ms`;
  }
  return String(item.value);
}

function MetricTile({ label, value, highlight = false }: { label: string; value: string; highlight?: boolean }) {
  return (
    <Box
      sx={{
        p: 1.5,
        borderRadius: "var(--radius-control)",
        bgcolor: "var(--input-surface)",
        border: highlight
          ? "1px solid color-mix(in srgb, var(--semantic-warning) 36%, transparent)"
          : "1px solid var(--card-glass-border)",
        boxShadow: "0 2px 8px -4px rgba(15, 23, 42, 0.05)",
        display: "flex",
        flexDirection: "column",
        gap: 0.5,
        minWidth: 0,
      }}
    >
      <Typography noWrap title={label} sx={{ fontSize: "0.74rem", fontWeight: 600, color: "var(--text-secondary)" }}>
        {label}
      </Typography>
      <Typography
        noWrap
        title={value}
        sx={{
          fontFamily: "var(--font-mono)",
          fontSize: "0.95rem",
          fontWeight: 700,
          color: highlight ? "var(--semantic-warning)" : "var(--text-primary)",
        }}
      >
        {value}
      </Typography>
    </Box>
  );
}

export function SystemLogsPage() {
  const { t } = useTranslation();
  const { api, ready, deviceConnected, connectionChecking } = useDeviceApi();
  const [logsState, setLogsState] = useState(
    createAsyncState<{
      health: HealthData | null;
      metrics: MetricsSnapshotData | null;
      diagnose: DiagnoseItem[];
    }>({ health: null, metrics: null, diagnose: [] }),
  );

  const loadLogs = useCallback((includeDiagnose = false) => {
    if (!ready || !deviceConnected) return;
    setLogsState((prev) => ({ ...prev, loading: true, error: "" }));
    void (async () => {
      try {
        const healthRes = await api.system.health();
        const metricsRes = healthRes.ok ? await api.system.metrics() : null;
        const diagnoseRes = includeDiagnose && metricsRes?.ok ? await api.system.diagnose() : null;
        const nextHealth = healthRes.ok && healthRes.data ? healthRes.data : null;
        const nextMetrics = metricsRes?.ok && metricsRes.data ? metricsRes.data : null;
        setLogsState((prev) => ({
          loading: false,
          error: !healthRes.ok
            ? (healthRes.error ?? "")
            : metricsRes && !metricsRes.ok
              ? (metricsRes.error ?? "")
              : diagnoseRes && !diagnoseRes.ok
                ? (diagnoseRes.error ?? "")
                : "",
          data: {
            health: nextHealth,
            metrics: nextMetrics,
            diagnose: diagnoseRes?.ok && diagnoseRes.data ? diagnoseRes.data : prev.data.diagnose,
          },
        }));
      } catch {
        setLogsState((prev) => ({ ...prev, loading: false, error: "config.errorNetwork" }));
      }
    })();
  }, [api.system, deviceConnected, ready]);

  useEffect(() => {
    if (!ready || !deviceConnected) {
      queueMicrotask(() => {
        setLogsState(createAsyncState({ health: null, metrics: null, diagnose: [] }));
      });
      return;
    }
    const id = window.setTimeout(() => loadLogs(false), 0);
    return () => window.clearTimeout(id);
  }, [deviceConnected, ready, loadLogs]);

  const severityColor = (s: string) =>
    s === "ok" ? "var(--semantic-success)" : s === "warn" ? "var(--semantic-warning)" : "var(--semantic-danger)";
  const showConnectionLoading = ready && connectionChecking && !deviceConnected;
  const showConnectState = !showConnectionLoading && (!ready || !deviceConnected);
  const hasLogData = Boolean(logsState.data.health || logsState.data.metrics || logsState.data.diagnose.length);
  const metricItems = buildSystemLogMetricItems(logsState.data.metrics);
  const logsErrorState = splitPageErrorState({
    hasData: hasLogData,
    loading: logsState.loading,
    error: logsState.error,
    suppress: showConnectState || showConnectionLoading,
  });

  const wifiValue =
    logsState.data.health?.network_status?.sta_connected === true
      ? t("device.wifiStaConnected")
      : logsState.data.health?.network_status?.sta_connected === false
        ? t("device.wifiStaDisconnected")
        : t("common.na");
  const lastErrRaw = logsState.data.health?.last_error;
  const lastErrValue = !lastErrRaw || lastErrRaw === "none" ? t("common.na") : lastErrRaw;

  return (
    <Box sx={PAGE_STACK_OUTER_SX}>
      <InlineAlert message={logsErrorState.inlineError} onRetry={() => loadLogs(false)} />
      <SettingsSection
        pinHeader
        surfaceTone={logsState.loading ? "loading" : "default"}
        sx={{ flex: 1, minHeight: 0 }}
        icon={<Os3dIcon src={OS_ICON_NAV["/system-logs"]} />}
        label={t("systemLogs.sectionLogs")}
        description={t("systemLogs.sectionDesc")}
        accessory={
          ready && deviceConnected ? (
            <Stack direction="row" spacing={1}>
              <Button size="small" variant="outlined" startIcon={<TroubleshootRounded fontSize="small" />} disabled={logsState.loading} onClick={() => loadLogs(true)}>
                {t("systemLogs.runDiagnose")}
              </Button>
              <Button size="small" variant="contained" startIcon={<RefreshRounded fontSize="small" />} disabled={logsState.loading} onClick={() => loadLogs(logsState.data.diagnose.length > 0)}>
                {t("systemLogs.refresh")}
              </Button>
            </Stack>
          ) : null
        }
      >
        {showConnectionLoading || logsState.loading ? (
          <PanelStateLoading><SectionLoadingSkeleton /></PanelStateLoading>
        ) : showConnectState ? (
          <PanelStateBlock tone="neutral" icon={<Os3dIcon src={OS_ICON_DASHBOARD.connection} variant="inline" />} title={ready ? t("device.connectFirst") : t("device.bannerNeedDevice")} description={t("systemLogs.connectDesc")} />
        ) : logsErrorState.blockingError ? (
          <PageLoadErrorState message={logsErrorState.blockingError} onRetry={() => loadLogs(false)} />
        ) : !hasLogData ? (
          <PanelStateBlock tone="neutral" icon={<Os3dIcon src={OS_ICON_NAV["/system-logs"]} />} title={t("systemLogs.emptyLogs")} />
        ) : (
          <Stack spacing={2.5}>
            {logsState.data.health ? (
              <FormSectionSub title={t("systemLogs.snapshotHealth")}>
                <Box sx={{ display: "grid", gridTemplateColumns: { xs: "1fr", sm: "repeat(2, minmax(0, 1fr))" }, gap: 1.5 }}>
                  <MetricTile label={t("systemLogs.healthWifi")} value={wifiValue} />
                  <MetricTile label={t("systemLogs.healthLastError")} value={lastErrValue} highlight={Boolean(lastErrRaw && lastErrRaw !== "none")} />
                </Box>
              </FormSectionSub>
            ) : null}
            {metricItems.length > 0 ? (
              <FormSectionSub title={t("systemLogs.snapshotMetrics")}>
                <Box sx={{ display: "grid", gridTemplateColumns: { xs: "repeat(2, minmax(0, 1fr))", sm: "repeat(3, minmax(0, 1fr))", lg: "repeat(4, minmax(0, 1fr))" }, gap: 1.25 }}>
                  {metricItems.map((item) => (
                    <MetricTile key={item.id} label={t(item.labelKey)} value={formatMetricValue(item)} highlight={(item.id.includes("error") || item.id.includes("fail")) && Number(item.value) > 0} />
                  ))}
                </Box>
              </FormSectionSub>
            ) : null}
            {logsState.data.diagnose.length > 0 ? (
              <FormSectionSub title={t("systemLogs.diagnoseTitle")}>
                <Stack spacing={1}>
                  {logsState.data.diagnose.map((item, idx) => {
                    const color = severityColor(item.severity);
                    return (
                      <Box key={idx} sx={{ p: 1.4, borderRadius: "var(--radius-control)", bgcolor: "var(--input-surface)", border: "1px solid var(--card-glass-border)", display: "flex", alignItems: "center", justifyContent: "space-between", gap: 1.5 }}>
                        <Stack direction="row" spacing={1.25} alignItems="center" sx={{ minWidth: 0 }}>
                          <Box sx={{ width: 8, height: 8, borderRadius: "50%", bgcolor: color, flexShrink: 0 }} />
                          <Typography sx={{ fontSize: "var(--font-size-body-sm)", color: "var(--text-primary)", fontWeight: 500 }}>
                            {item.message}
                          </Typography>
                        </Stack>
                        <Typography sx={{ flexShrink: 0, fontFamily: "var(--font-mono)", fontSize: "0.72rem", fontWeight: 700, px: 1, py: 0.3, borderRadius: "var(--radius-full)", color, bgcolor: `color-mix(in srgb, ${color} 12%, transparent)` }}>
                          {t(`systemLogs.severity.${item.severity}`, { defaultValue: item.severity })} · {item.category}
                        </Typography>
                      </Box>
                    );
                  })}
                </Stack>
              </FormSectionSub>
            ) : null}
          </Stack>
        )}
      </SettingsSection>
    </Box>
  );
}
