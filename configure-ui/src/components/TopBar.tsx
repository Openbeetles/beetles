import { useEffect, useState, type MouseEvent } from "react";
import Box from "@mui/material/Box";
import Divider from "@mui/material/Divider";
import IconButton from "@mui/material/IconButton";
import Menu from "@mui/material/Menu";
import MenuItem from "@mui/material/MenuItem";
import Stack from "@mui/material/Stack";
import Tooltip from "@mui/material/Tooltip";
import Typography from "@mui/material/Typography";
import TuneRounded from "@mui/icons-material/TuneRounded";
import WifiRounded from "@mui/icons-material/WifiRounded";
import WifiOffRounded from "@mui/icons-material/WifiOffRounded";
import { useTranslation } from "react-i18next";
import { BeetleIcon } from "./BeetleIcon";
import { pressureColor } from "./deviceStatusBarHelpers";
import { STATUS_BAR_HEIGHT } from "../config/layout";
import { useDesktopWindows } from "../desktop/desktopWindowContext";
import type { DesktopWindowId } from "../desktop/windowTypes";
import { useAppPreferences } from "../hooks/useAppPreferences";
import { useDevice } from "../hooks/useDevice";
import { useDeviceApi } from "../hooks/useDeviceApi";
import { formatCompactBytes, useShellStatusTelemetry } from "../hooks/useShellStatusTelemetry";
import { pressureLabelKey } from "../pages/deviceHomeViewModel";
import { isMacTauriWindow } from "../runtime/desktopEnvironment";
import { SHELL_TITLEBAR_CHROME_SX } from "../theme/shellChromeSurface";
import { enabledChannelLabelKey } from "../types/appConfig";

function displayHost(baseUrl: string): string {
  try {
    return new URL(baseUrl).host;
  } catch {
    return baseUrl;
  }
}

export interface TopBarProps {
  onRequestRestart?: () => void;
}

const MENU_ITEM_SX = {
  fontSize: "0.8125rem",
  fontWeight: 500,
  minHeight: 28,
  py: 0.4,
  px: 1.5,
  mx: 0.5,
  borderRadius: "6px",
  color: "var(--text-primary)",
  "&:hover": {
    bgcolor: "var(--primary)",
    color: "var(--primary-fg)",
  },
} as const;

const STATUS_ITEM_SX = {
  display: "inline-flex",
  alignItems: "center",
  gap: 0.55,
  height: 24,
  px: 0.75,
  borderRadius: "6px",
  fontSize: "0.75rem",
  fontWeight: 600,
  color: "var(--text-primary)",
  lineHeight: 1,
  whiteSpace: "nowrap",
} as const;

export function TopBar({ onRequestRestart }: TopBarProps) {
  const { t } = useTranslation();
  const { baseUrl } = useDevice();
  const { appMode, deviceConnected, connectionChecking } = useDeviceApi();
  const { osPreset, statusBarShowTelemetry, statusBarShowSeconds } = useAppPreferences();
  const isUbuntu = osPreset === "ubuntu";
  const { health, resource } = useShellStatusTelemetry(statusBarShowTelemetry);
  const { focusedWindowId, monitorSection, extensionsSection, openWindow, openSettingsSection } = useDesktopWindows();
  const macTauri = isMacTauriWindow();
  const [menuAnchor, setMenuAnchor] = useState<HTMLElement | null>(null);
  const [nowText, setNowText] = useState("");

  useEffect(() => {
    const updateClock = () => {
      const d = new Date();
      setNowText(
        d.toLocaleTimeString([], {
          hour: "2-digit",
          minute: "2-digit",
          ...(statusBarShowSeconds ? { second: "2-digit" } : {}),
          hour12: false,
        }),
      );
    };
    updateClock();
    const timer = globalThis.setInterval(updateClock, statusBarShowSeconds ? 1000 : 15_000);
    return () => globalThis.clearInterval(timer);
  }, [statusBarShowSeconds]);

  const windowTitleMap: Record<DesktopWindowId, string> = {
    settings: t("nav.systemConfig"),
    monitor: monitorSection === "logs" ? t("nav.systemLogs") : t("settings.menuAboutDevice"),
    extensions: extensionsSection === "tools" ? t("nav.tools") : t("nav.skills"),
    chat: t("chat.title"),
    flasher: t("device.flashModalTitle"),
  };
  const activeAppLabel = focusedWindowId ? windowTitleMap[focusedWindowId] : "Beetle OS";

  const pressureKey = pressureLabelKey(resource?.pressure);
  const localizedPressure = pressureKey ? t(pressureKey) : resource?.pressure;
  const sramFree = formatCompactBytes(resource?.heap_free_internal);
  const psramFree = formatCompactBytes(resource?.heap_free_spiram);
  const pressureTooltip = [
    localizedPressure ? `${t("settings.statusPressurePrefix")}: ${localizedPressure}` : null,
    sramFree ? `SRAM: ${sramFree}` : null,
    psramFree ? `PSRAM: ${psramFree}` : null,
  ]
    .filter(Boolean)
    .join(" · ");
  const activeChannelId = health?.current_channel?.id?.trim() ?? "";

  return (
    <Box
      component="header"
      data-tauri-drag-region={macTauri ? "" : undefined}
      sx={{
        position: "relative",
        flexShrink: 0,
        height: STATUS_BAR_HEIGHT,
        minHeight: STATUS_BAR_HEIGHT,
        display: "flex",
        alignItems: "center",
        justifyContent: "space-between",
        pl: macTauri ? "80px" : 1.5,
        pr: 1.75,
        gap: 1.5,
        ...SHELL_TITLEBAR_CHROME_SX,
        borderBottom: "1px solid var(--form-outline-rest)",
        userSelect: "none",
      }}
    >
      <Stack direction="row" alignItems="center" spacing={0.75} sx={{ minWidth: 0 }}>
        <Box
          component="button"
          type="button"
          onClick={(e: MouseEvent<HTMLElement>) => setMenuAnchor(e.currentTarget)}
          aria-label={t("settings.systemMenu")}
          sx={{
            display: "inline-flex",
            alignItems: "center",
            justifyContent: "center",
            gap: 0.75,
            height: 24,
            px: isUbuntu ? 1.1 : 0.9,
            borderRadius: isUbuntu ? "999px" : "6px",
            border: "none",
            bgcolor: menuAnchor ? "color-mix(in srgb, var(--foreground) 10%, transparent)" : "transparent",
            color: "var(--text-primary)",
            cursor: "pointer",
            font: "inherit",
            "&:hover": { bgcolor: "color-mix(in srgb, var(--foreground) 6%, transparent)" },
          }}
        >
          {isUbuntu ? (
            <Box sx={{ width: 14, height: 4, borderRadius: "999px", bgcolor: "var(--primary)" }} />
          ) : (
            <BeetleIcon aria-hidden animationActive={Boolean(menuAnchor)} sx={{ width: 17, height: 17 }} />
          )}
        </Box>

        <Typography noWrap sx={{ fontSize: "0.82rem", fontWeight: 700, color: "var(--text-primary)", px: 0.5 }}>
          {activeAppLabel}
        </Typography>
      </Stack>

      {isUbuntu && nowText ? (
        <Typography
          component="span"
          sx={{
            position: "absolute",
            left: "50%",
            transform: "translateX(-50%)",
            fontFamily: "var(--font-mono)",
            fontSize: "0.78rem",
            fontWeight: 700,
            color: "var(--text-primary)",
            fontVariantNumeric: "tabular-nums",
            display: { xs: "none", md: "inline" },
          }}
        >
          {nowText}
        </Typography>
      ) : null}

      <Menu
        anchorEl={menuAnchor}
        open={Boolean(menuAnchor)}
        onClose={() => setMenuAnchor(null)}
        slotProps={{
          paper: {
            sx: {
              mt: 0.6,
              minWidth: 196,
              py: 0.5,
              borderRadius: "11px",
              bgcolor: "var(--dialog-glass)",
              backdropFilter: "blur(36px) saturate(180%)",
              WebkitBackdropFilter: "blur(36px) saturate(180%)",
              border: "1px solid var(--card-glass-border)",
              boxShadow: "var(--card-glass-shadow)",
            },
          },
        }}
      >
        <MenuItem onClick={() => { setMenuAnchor(null); openWindow("monitor"); }} sx={MENU_ITEM_SX}>
          {t("settings.menuAboutDevice")}
        </MenuItem>
        <MenuItem onClick={() => { setMenuAnchor(null); openWindow("settings"); }} sx={MENU_ITEM_SX}>
          {t("nav.systemConfig")}…
        </MenuItem>
        <MenuItem onClick={() => { setMenuAnchor(null); openWindow("extensions"); }} sx={MENU_ITEM_SX}>
          {t("nav.skills")}…
        </MenuItem>
        {appMode === "ready" ? (
          <MenuItem onClick={() => { setMenuAnchor(null); openWindow("chat"); }} sx={MENU_ITEM_SX}>
            {t("settings.menuOpenChat")}
          </MenuItem>
        ) : null}
        <Divider sx={{ my: 0.5, mx: 1 }} />
        <MenuItem onClick={() => { setMenuAnchor(null); openSettingsSection("dock"); }} sx={MENU_ITEM_SX}>
          {t("settings.menuDesktopPrefs")}
        </MenuItem>
        <MenuItem onClick={() => { setMenuAnchor(null); openWindow("flasher"); }} sx={MENU_ITEM_SX}>
          {t("settings.menuFlashFirmware")}
        </MenuItem>
        {deviceConnected && onRequestRestart ? <Divider sx={{ my: 0.5, mx: 1 }} /> : null}
        {deviceConnected && onRequestRestart ? (
          <MenuItem
            onClick={() => { setMenuAnchor(null); onRequestRestart(); }}
            sx={{ ...MENU_ITEM_SX, color: "var(--semantic-danger)" }}
          >
            {t("device.restart")}…
          </MenuItem>
        ) : null}
      </Menu>

      <Stack direction="row" alignItems="center" spacing={0.5} sx={{ flexShrink: 0 }}>
        {statusBarShowTelemetry && appMode === "ready" ? (
          <Stack direction="row" alignItems="center" spacing={0.5} sx={{ display: { xs: "none", md: "flex" } }}>
            {health?.network_status ? (
              <Box sx={STATUS_ITEM_SX}>
                {health.network_status.sta_connected ? (
                  <WifiRounded sx={{ fontSize: 14, color: "var(--semantic-success)" }} />
                ) : (
                  <WifiOffRounded sx={{ fontSize: 14, color: "var(--semantic-warning)" }} />
                )}
                <span>{health.network_status.sta_connected ? t("settings.statusWifiOn") : t("settings.statusWifiOff")}</span>
              </Box>
            ) : null}
            {localizedPressure ? (
              <Tooltip title={pressureTooltip}>
                <Box sx={STATUS_ITEM_SX}>
                  <Box sx={{ width: 6.5, height: 6.5, borderRadius: "50%", bgcolor: pressureColor(resource?.pressure) }} />
                  <span>{t("settings.statusPressurePrefix")} {localizedPressure}</span>
                </Box>
              </Tooltip>
            ) : null}
            {activeChannelId ? (
              <Box sx={{ ...STATUS_ITEM_SX, color: "var(--text-secondary)" }}>
                <span>{t(enabledChannelLabelKey(activeChannelId))}</span>
              </Box>
            ) : null}
          </Stack>
        ) : null}

        <Tooltip title={deviceConnected && baseUrl ? baseUrl : t("device.pageTitle")}>
          <Box
            component="button"
            type="button"
            onClick={() => openSettingsSection("connection")}
            sx={{
              ...STATUS_ITEM_SX,
              border: "none",
              bgcolor: "transparent",
              cursor: "pointer",
              font: "inherit",
              "&:hover": { bgcolor: "color-mix(in srgb, var(--foreground) 6%, transparent)" },
            }}
          >
            <Box
              sx={{
                width: 6.5,
                height: 6.5,
                borderRadius: "50%",
                bgcolor: deviceConnected ? "var(--semantic-success)" : connectionChecking ? "var(--text-tertiary)" : "var(--semantic-danger)",
              }}
            />
            <Typography component="span" noWrap sx={{ fontFamily: "var(--font-mono)", fontSize: "0.73rem", color: "var(--text-secondary)", maxWidth: 140 }}>
              {deviceConnected && baseUrl ? displayHost(baseUrl) : connectionChecking ? t("device.connecting") : t("device.notConnected")}
            </Typography>
          </Box>
        </Tooltip>

        <Tooltip title={t("settings.title")}>
          <IconButton
            size="small"
            onClick={() => openSettingsSection("appearance")}
            aria-label={t("settings.title")}
            sx={{ width: 26, height: 26, borderRadius: "6px", color: "var(--text-primary)" }}
          >
            <TuneRounded sx={{ fontSize: 15 }} />
          </IconButton>
        </Tooltip>

        {nowText && !isUbuntu ? (
          <Typography component="span" sx={{ fontFamily: "var(--font-mono)", fontSize: "0.76rem", fontWeight: 600, color: "var(--text-primary)", fontVariantNumeric: "tabular-nums", pl: 0.5, display: { xs: "none", sm: "inline" } }}>
            {nowText}
          </Typography>
        ) : null}
      </Stack>
    </Box>
  );
}
