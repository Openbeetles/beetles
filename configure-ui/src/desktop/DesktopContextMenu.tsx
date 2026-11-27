import Divider from "@mui/material/Divider";
import ListItemIcon from "@mui/material/ListItemIcon";
import ListItemText from "@mui/material/ListItemText";
import Menu from "@mui/material/Menu";
import MenuItem from "@mui/material/MenuItem";
import ChatBubbleOutlineRoundedIcon from "@mui/icons-material/ChatBubbleOutlineRounded";
import DarkModeOutlinedIcon from "@mui/icons-material/DarkModeOutlined";
import DashboardCustomizeOutlinedIcon from "@mui/icons-material/DashboardCustomizeOutlined";
import LightModeOutlinedIcon from "@mui/icons-material/LightModeOutlined";
import MonitorHeartOutlinedIcon from "@mui/icons-material/MonitorHeartOutlined";
import SettingsOutlinedIcon from "@mui/icons-material/SettingsOutlined";
import TuneRoundedIcon from "@mui/icons-material/TuneRounded";
import { useTranslation } from "react-i18next";
import { useAppPreferences } from "../hooks/useAppPreferences";
import { useDeviceApi } from "../hooks/useDeviceApi";
import { useDesktopWindows } from "./desktopWindowContext";

export interface DesktopContextMenuProps {
  position: { top: number; left: number } | null;
  onClose: () => void;
}

export function DesktopContextMenu({ position, onClose }: DesktopContextMenuProps) {
  const { t } = useTranslation();
  const { appMode, deviceConnected } = useDeviceApi();
  const { themeMode, setThemeMode, desktopShowWidgets, setDesktopShowWidgets } = useAppPreferences();
  const { openWindow, openSettingsSection } = useDesktopWindows();

  const ready = appMode === "ready" && deviceConnected;

  const runAndClose = (fn: () => void) => {
    onClose();
    fn();
  };

  return (
    <Menu
      open={Boolean(position)}
      onClose={onClose}
      anchorReference="anchorPosition"
      anchorPosition={position ?? undefined}
      slotProps={{
        paper: {
          sx: {
            minWidth: 224,
            py: 0.6,
            borderRadius: "14px",
          },
        },
      }}
    >
      <MenuItem dense onClick={() => runAndClose(() => openWindow("monitor"))}>
        <ListItemIcon sx={{ minWidth: "28px !important" }}>
          <MonitorHeartOutlinedIcon sx={{ fontSize: 17, color: "var(--text-secondary)" }} />
        </ListItemIcon>
        <ListItemText primary={t("settings.ctxOpenMonitor")} primaryTypographyProps={{ fontSize: "0.82rem", fontWeight: 500 }} />
      </MenuItem>

      {ready ? (
        <MenuItem dense onClick={() => runAndClose(() => openWindow("chat"))}>
          <ListItemIcon sx={{ minWidth: "28px !important" }}>
            <ChatBubbleOutlineRoundedIcon sx={{ fontSize: 17, color: "var(--text-secondary)" }} />
          </ListItemIcon>
          <ListItemText primary={t("settings.ctxOpenChat")} primaryTypographyProps={{ fontSize: "0.82rem", fontWeight: 500 }} />
        </MenuItem>
      ) : null}

      <MenuItem dense onClick={() => runAndClose(() => openWindow("settings"))}>
        <ListItemIcon sx={{ minWidth: "28px !important" }}>
          <SettingsOutlinedIcon sx={{ fontSize: 17, color: "var(--text-secondary)" }} />
        </ListItemIcon>
        <ListItemText primary={t("settings.ctxOpenSettings")} primaryTypographyProps={{ fontSize: "0.82rem", fontWeight: 500 }} />
      </MenuItem>

      <Divider sx={{ my: 0.5 }} />

      <MenuItem dense onClick={() => runAndClose(() => setThemeMode(themeMode === "dark" ? "light" : "dark"))}>
        <ListItemIcon sx={{ minWidth: "28px !important" }}>
          {themeMode === "dark" ? (
            <LightModeOutlinedIcon sx={{ fontSize: 17, color: "var(--text-secondary)" }} />
          ) : (
            <DarkModeOutlinedIcon sx={{ fontSize: 17, color: "var(--text-secondary)" }} />
          )}
        </ListItemIcon>
        <ListItemText primary={t("settings.ctxToggleTheme")} primaryTypographyProps={{ fontSize: "0.82rem", fontWeight: 500 }} />
      </MenuItem>

      <MenuItem dense onClick={() => runAndClose(() => setDesktopShowWidgets(!desktopShowWidgets))}>
        <ListItemIcon sx={{ minWidth: "28px !important" }}>
          <DashboardCustomizeOutlinedIcon sx={{ fontSize: 17, color: "var(--text-secondary)" }} />
        </ListItemIcon>
        <ListItemText primary={t("settings.ctxToggleWidgets")} primaryTypographyProps={{ fontSize: "0.82rem", fontWeight: 500 }} />
      </MenuItem>

      <MenuItem dense onClick={() => runAndClose(() => openSettingsSection("dock"))}>
        <ListItemIcon sx={{ minWidth: "28px !important" }}>
          <TuneRoundedIcon sx={{ fontSize: 17, color: "var(--text-secondary)" }} />
        </ListItemIcon>
        <ListItemText primary={t("settings.ctxDockPrefs")} primaryTypographyProps={{ fontSize: "0.82rem", fontWeight: 500 }} />
      </MenuItem>
    </Menu>
  );
}
