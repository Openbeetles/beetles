import Box from "@mui/material/Box";
import Stack from "@mui/material/Stack";
import Typography from "@mui/material/Typography";
import { useTranslation } from "react-i18next";
import { BeetleIcon } from "../components/BeetleIcon";
import { pressureColor } from "../components/deviceStatusBarHelpers";
import { useAppPreferences } from "../hooks/useAppPreferences";
import { useDevice } from "../hooks/useDevice";
import { useDeviceApi } from "../hooks/useDeviceApi";
import { formatCompactBytes, useShellStatusTelemetry } from "../hooks/useShellStatusTelemetry";
import { pressureLabelKey } from "../pages/deviceHomeViewModel";
import { enabledChannelLabelKey } from "../types/appConfig";
import { useDesktopWindows } from "./desktopWindowContext";
import { QuartzClockWidget } from "./QuartzClockWidget";

const WIDGET_CARD_SX = {
  width: 288,
  p: 2,
  borderRadius: "22px",
  bgcolor: "var(--card-glass)",
  border: "1px solid var(--card-glass-border)",
  boxShadow: "var(--card-glass-shadow)",
  backdropFilter: "blur(32px) saturate(175%)",
  WebkitBackdropFilter: "blur(32px) saturate(175%)",
  cursor: "pointer",
  textAlign: "left",
  font: "inherit",
  color: "inherit",
  appearance: "none",
  transition: "transform 180ms ease, background-color 180ms ease",
  "&:hover": {
    transform: "translateY(-2px)",
  },
} as const;

const RING_RADIUS = 24;
const RING_CIRCUMFERENCE = 2 * Math.PI * RING_RADIUS;

export function DesktopWidgets() {
  const { t } = useTranslation();
  const { desktopShowWidgets } = useAppPreferences();
  const { baseUrl } = useDevice();
  const { appMode, deviceConnected } = useDeviceApi();
  const { health, resource } = useShellStatusTelemetry(desktopShowWidgets);
  const { openWindow, openMonitorSection, openSettingsSection } = useDesktopWindows();

  if (!desktopShowWidgets) return null;

  const ready = appMode === "ready" && deviceConnected;
  const pKey = pressureLabelKey(resource?.pressure);
  const pLabel = pKey ? t(pKey) : t("common.na");
  const sram = formatCompactBytes(resource?.heap_free_internal);
  const psram = formatCompactBytes(resource?.heap_free_spiram);
  const channelId = health?.current_channel?.id?.trim() ?? "";

  const storageUsedKb = resource?.storage_used_kb;
  const storageTotalKb = resource?.storage_total_kb;
  const storagePct =
    storageUsedKb != null && storageTotalKb != null && storageTotalKb > 0
      ? Math.min(100, Math.max(0, Math.round((storageUsedKb / storageTotalKb) * 100)))
      : null;
  const ringOffset =
    storagePct != null ? RING_CIRCUMFERENCE * (1 - storagePct / 100) : RING_CIRCUMFERENCE;

  return (
    <Stack
      spacing={1.75}
      sx={{
        position: "absolute",
        top: 22,
        right: 26,
        zIndex: 1,
        display: { xs: "none", md: "flex" },
        userSelect: "none",
      }}
    >
      <QuartzClockWidget
        wallClockTrusted={health?.network_status?.wall_clock_trusted}
        onClick={() => openSettingsSection("dock")}
      />

      <Box
        component="button"
        type="button"
        onClick={() => (ready ? openMonitorSection("overview") : openSettingsSection("connection"))}
        sx={WIDGET_CARD_SX}
      >
        <Stack direction="row" spacing={1.25} alignItems="center" justifyContent="space-between">
          <Stack direction="row" spacing={1.25} alignItems="center" sx={{ minWidth: 0 }}>
            <Box
              sx={{
                width: 40,
                height: 40,
                borderRadius: "13px",
                bgcolor: "color-mix(in srgb, var(--primary) 12%, var(--window-group-surface))",
                display: "grid",
                placeItems: "center",
                flexShrink: 0,
              }}
            >
              <BeetleIcon motion="idle" sx={{ width: 25, height: 25 }} />
            </Box>
            <Box sx={{ minWidth: 0 }}>
              <Typography sx={{ fontFamily: "var(--font-brand)", fontSize: "0.78rem", fontWeight: 700 }}>
                BEETLE OS
              </Typography>
              <Stack direction="row" spacing={0.6} alignItems="center" sx={{ mt: 0.2 }}>
                <Box
                  sx={{
                    width: 6.5,
                    height: 6.5,
                    borderRadius: "50%",
                    bgcolor: ready ? "var(--semantic-success)" : "var(--semantic-warning)",
                  }}
                />
                <Typography noWrap sx={{ fontSize: "0.73rem", color: "var(--text-secondary)", fontFamily: "var(--font-mono)" }}>
                  {ready && baseUrl ? baseUrl.replace(/^https?:\/\//, "") : t("device.notConnected")}
                </Typography>
              </Stack>
            </Box>
          </Stack>

          {ready && channelId ? (
            <Box
              sx={{
                px: 1,
                py: 0.35,
                borderRadius: "999px",
                bgcolor: "var(--window-group-surface)",
                fontSize: "0.68rem",
                fontWeight: 700,
                color: "var(--primary)",
                flexShrink: 0,
              }}
            >
              {t(enabledChannelLabelKey(channelId))}
            </Box>
          ) : null}
        </Stack>

        {ready ? (
          <Stack
            direction="row"
            spacing={1.75}
            alignItems="center"
            sx={{
              mt: 1.75,
              pt: 1.5,
              borderTop: "1px solid var(--form-outline-rest)",
            }}
          >
            {storagePct != null ? (
              <Box sx={{ position: "relative", width: 60, height: 60, flexShrink: 0, display: "grid", placeItems: "center" }}>
                <svg viewBox="0 0 60 60" width="60" height="60" aria-hidden="true">
                  <circle cx="30" cy="30" r={RING_RADIUS} fill="none" stroke="rgba(148, 163, 184, 0.22)" strokeWidth="5.5" />
                  <circle
                    cx="30"
                    cy="30"
                    r={RING_RADIUS}
                    fill="none"
                    stroke="var(--primary)"
                    strokeWidth="5.5"
                    strokeLinecap="round"
                    strokeDasharray={RING_CIRCUMFERENCE}
                    strokeDashoffset={ringOffset}
                    transform="rotate(-90 30 30)"
                  />
                </svg>
                <Typography sx={{ position: "absolute", fontFamily: "var(--font-mono)", fontSize: "0.72rem", fontWeight: 700 }}>
                  {storagePct}%
                </Typography>
              </Box>
            ) : null}

            <Box sx={{ flex: 1, minWidth: 0, display: "grid", gridTemplateColumns: "1fr 1fr", gap: 0.9 }}>
              <Box>
                <Typography sx={{ fontSize: "0.66rem", color: "var(--text-tertiary)" }}>{t("device.systemStatusPressure")}</Typography>
                <Typography noWrap sx={{ fontSize: "0.8rem", fontWeight: 700, color: pressureColor(resource?.pressure) }}>
                  {pLabel}
                </Typography>
              </Box>
              <Box onClick={(e) => { e.stopPropagation(); openWindow("monitor"); }}>
                <Typography sx={{ fontSize: "0.66rem", color: "var(--text-tertiary)" }}>Flash</Typography>
                <Typography noWrap sx={{ fontFamily: "var(--font-mono)", fontSize: "0.76rem", fontWeight: 700 }}>
                  {storageUsedKb != null ? `${storageUsedKb} KB` : t("common.na")}
                </Typography>
              </Box>
              <Box>
                <Typography sx={{ fontSize: "0.66rem", color: "var(--text-tertiary)" }}>SRAM</Typography>
                <Typography noWrap sx={{ fontFamily: "var(--font-mono)", fontSize: "0.78rem", fontWeight: 700 }}>
                  {sram ?? t("common.na")}
                </Typography>
              </Box>
              <Box>
                <Typography sx={{ fontSize: "0.66rem", color: "var(--text-tertiary)" }}>PSRAM</Typography>
                <Typography noWrap sx={{ fontFamily: "var(--font-mono)", fontSize: "0.78rem", fontWeight: 700 }}>
                  {psram ?? t("common.na")}
                </Typography>
              </Box>
            </Box>
          </Stack>
        ) : null}
      </Box>
    </Stack>
  );
}
