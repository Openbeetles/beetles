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
import WifiOffRounded from "@mui/icons-material/WifiOffRounded";
import WifiRounded from "@mui/icons-material/WifiRounded";
import { useTranslation } from "react-i18next";
import { pressureColor } from "../components/deviceStatusBarHelpers";
import { useAppPreferences } from "../hooks/useAppPreferences";
import { useDevice } from "../hooks/useDevice";
import { useDeviceApi } from "../hooks/useDeviceApi";
import { useShellStatusTelemetry } from "../hooks/useShellStatusTelemetry";
import { pressureLabelKey } from "../pages/deviceHomeViewModel";
import { useDesktopWindows } from "./desktopWindowContext";

export function WindowsStartButton({
  buttonSize,
  onRequestRestart,
}: {
  buttonSize: number;
  onRequestRestart: () => void;
}) {
  const { t } = useTranslation();
  const { appMode, deviceConnected } = useDeviceApi();
  const { openWindow, openSettingsSection } = useDesktopWindows();
  const [anchorEl, setAnchorEl] = useState<HTMLElement | null>(null);

  const itemSx = {
    fontSize: "0.82rem",
    fontWeight: 500,
    minHeight: 32,
    mx: 0.5,
    borderRadius: "7px",
  } as const;

  return (
    <>
      <Tooltip title="Start · Beetle OS" placement="top">
        <IconButton
          size="small"
          aria-label={t("settings.systemMenu")}
          onClick={(e: MouseEvent<HTMLElement>) => setAnchorEl(e.currentTarget)}
          sx={{
            width: buttonSize,
            height: buttonSize,
            borderRadius: "10px",
            bgcolor: anchorEl ? "color-mix(in srgb, var(--window-group-surface) 80%, transparent)" : "transparent",
            "&:hover": { bgcolor: "color-mix(in srgb, var(--window-group-surface) 60%, transparent)" },
          }}
        >
          <svg viewBox="0 0 24 24" width="21" height="21" aria-hidden="true">
            <rect x="2.5" y="2.5" width="8.6" height="8.6" rx="1.6" fill="#38bdf8" />
            <rect x="12.9" y="2.5" width="8.6" height="8.6" rx="1.6" fill="#0ea5e9" />
            <rect x="2.5" y="12.9" width="8.6" height="8.6" rx="1.6" fill="#0284c7" />
            <rect x="12.9" y="12.9" width="8.6" height="8.6" rx="1.6" fill="#2563eb" />
          </svg>
        </IconButton>
      </Tooltip>

      <Menu
        anchorEl={anchorEl}
        open={Boolean(anchorEl)}
        onClose={() => setAnchorEl(null)}
        anchorOrigin={{ vertical: "top", horizontal: "center" }}
        transformOrigin={{ vertical: "bottom", horizontal: "center" }}
        slotProps={{ paper: { sx: { mb: 1, minWidth: 214, py: 0.75, borderRadius: "12px" } } }}
      >
        <MenuItem sx={itemSx} onClick={() => { setAnchorEl(null); openWindow("monitor"); }}>
          {t("settings.menuAboutDevice")}
        </MenuItem>
        <MenuItem sx={itemSx} onClick={() => { setAnchorEl(null); openWindow("settings"); }}>
          {t("nav.systemConfig")}…
        </MenuItem>
        <MenuItem sx={itemSx} onClick={() => { setAnchorEl(null); openWindow("extensions"); }}>
          {t("nav.skills")}…
        </MenuItem>
        {appMode === "ready" ? (
          <MenuItem sx={itemSx} onClick={() => { setAnchorEl(null); openWindow("chat"); }}>
            {t("settings.menuOpenChat")}
          </MenuItem>
        ) : null}
        <Divider sx={{ my: 0.5, mx: 1 }} />
        <MenuItem sx={itemSx} onClick={() => { setAnchorEl(null); openSettingsSection("appearance"); }}>
          {t("settings.menuDesktopPrefs")}
        </MenuItem>
        <MenuItem sx={itemSx} onClick={() => { setAnchorEl(null); openWindow("flasher"); }}>
          {t("settings.menuFlashFirmware")}
        </MenuItem>
        {deviceConnected ? <Divider sx={{ my: 0.5, mx: 1 }} /> : null}
        {deviceConnected ? (
          <MenuItem sx={{ ...itemSx, color: "var(--semantic-danger)" }} onClick={() => { setAnchorEl(null); onRequestRestart(); }}>
            {t("device.restart")}…
          </MenuItem>
        ) : null}
      </Menu>
    </>
  );
}

export function WindowsSystemTray() {
  const { t } = useTranslation();
  const { baseUrl } = useDevice();
  const { appMode, deviceConnected } = useDeviceApi();
  const { statusBarShowTelemetry, statusBarShowSeconds } = useAppPreferences();
  const { health, resource } = useShellStatusTelemetry(statusBarShowTelemetry);
  const { openSettingsSection } = useDesktopWindows();
  const [clock, setClock] = useState<{ time: string; date: string }>({ time: "", date: "" });

  useEffect(() => {
    const tick = () => {
      const d = new Date();
      setClock({
        time: d.toLocaleTimeString([], {
          hour: "2-digit",
          minute: "2-digit",
          ...(statusBarShowSeconds ? { second: "2-digit" } : {}),
          hour12: false,
        }),
        date: `${d.getFullYear()}/${d.getMonth() + 1}/${d.getDate()}`,
      });
    };
    tick();
    const timer = globalThis.setInterval(tick, statusBarShowSeconds ? 1000 : 15_000);
    return () => globalThis.clearInterval(timer);
  }, [statusBarShowSeconds]);

  const pKey = pressureLabelKey(resource?.pressure);

  return (
    <Stack direction="row" spacing={0.75} alignItems="center" sx={{ minWidth: 210, justifyContent: "flex-end", display: { xs: "none", md: "flex" } }}>
      {statusBarShowTelemetry && appMode === "ready" ? (
        <Stack
          direction="row"
          spacing={0.85}
          alignItems="center"
          onClick={() => openSettingsSection("connection")}
          sx={{ px: 1, py: 0.5, borderRadius: "7px", cursor: "pointer", "&:hover": { bgcolor: "color-mix(in srgb, var(--foreground) 6%, transparent)" } }}
        >
          {health?.network_status?.sta_connected ? (
            <WifiRounded sx={{ fontSize: 15, color: "var(--text-primary)" }} />
          ) : (
            <WifiOffRounded sx={{ fontSize: 15, color: "var(--semantic-warning)" }} />
          )}
          <Tooltip title={pKey ? `${t("settings.statusPressurePrefix")}: ${t(pKey)}` : ""}>
            <Box sx={{ width: 7, height: 7, borderRadius: "50%", bgcolor: pressureColor(resource?.pressure) }} />
          </Tooltip>
          <Typography noWrap sx={{ fontFamily: "var(--font-mono)", fontSize: "0.71rem", color: "var(--text-secondary)", maxWidth: 112 }}>
            {deviceConnected && baseUrl ? baseUrl.replace(/^https?:\/\//, "") : t("device.notConnected")}
          </Typography>
        </Stack>
      ) : null}

      <IconButton size="small" onClick={() => openSettingsSection("appearance")} sx={{ width: 28, height: 28, borderRadius: "7px" }}>
        <TuneRounded sx={{ fontSize: 15 }} />
      </IconButton>

      <Box sx={{ textAlign: "right", pl: 0.5, lineHeight: 1.15 }}>
        <Typography sx={{ fontFamily: "var(--font-mono)", fontSize: "0.73rem", fontWeight: 600, lineHeight: 1.2 }}>
          {clock.time}
        </Typography>
        <Typography sx={{ fontFamily: "var(--font-mono)", fontSize: "0.66rem", color: "var(--text-secondary)", lineHeight: 1.15 }}>
          {clock.date}
        </Typography>
      </Box>
    </Stack>
  );
}
