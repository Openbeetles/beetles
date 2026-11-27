import { useState, type MouseEvent } from "react";
import Box from "@mui/material/Box";
import IconButton from "@mui/material/IconButton";
import Stack from "@mui/material/Stack";
import Tooltip from "@mui/material/Tooltip";
import { useTranslation } from "react-i18next";
import * as systemApi from "../api/endpoints/system";
import { ConfirmDialog } from "./ConfirmDialog";
import { Os3dIcon } from "./Os3dIcon";
import {
  OS_ICON_DASHBOARD,
  OS_ICON_NAV,
  OS_ICON_SHELL,
} from "../config/osIcons";
import type { DockSize } from "../contexts/appPreferencesContext";
import { useDesktopWindows } from "../desktop/desktopWindowContext";
import { WindowsStartButton, WindowsSystemTray } from "../desktop/WindowsTaskbarTray";
import type { DesktopWindowId } from "../desktop/windowTypes";
import { useAppPreferences } from "../hooks/useAppPreferences";
import { useDevice } from "../hooks/useDevice";
import { useDeviceApi } from "../hooks/useDeviceApi";
import { useToast } from "../hooks/useToast";
import { translateApiError } from "../i18n/apiErrors";
import { setRestartPending } from "../store/deviceStatusStore";
import { SHELL_TASKBAR_CHROME_SX } from "../theme/shellChromeSurface";

const DOCK_SIZE_MAP: Record<DockSize, { button: number; icon: number }> = {
  compact: { button: 40, icon: 30 },
  standard: { button: 48, icon: 36 },
  large: { button: 54, icon: 42 },
};

const DOCK_MAGNIFY_SCALE = [1.26, 1.11, 1.03] as const;
const DOCK_MAGNIFY_SHIFT_PX = [8, 3, 1] as const;

export interface TaskbarProps {
  restartConfirmOpen?: boolean;
  onRestartConfirmOpenChange?: (open: boolean) => void;
}

interface DockAppItem {
  id: DesktopWindowId;
  labelKey: string;
  iconSrc: string;
  requiresReady?: boolean;
}

const DOCK_APPS: DockAppItem[] = [
  { id: "monitor", labelKey: "settings.menuAboutDevice", iconSrc: OS_ICON_DASHBOARD.deviceInfo },
  { id: "settings", labelKey: "nav.systemConfig", iconSrc: OS_ICON_NAV["/system-config"] },
  { id: "extensions", labelKey: "nav.skills", iconSrc: OS_ICON_NAV["/skills"], requiresReady: true },
  { id: "chat", labelKey: "chat.title", iconSrc: OS_ICON_NAV["/channels-config"], requiresReady: true },
];

export function Taskbar({
  restartConfirmOpen,
  onRestartConfirmOpenChange,
}: TaskbarProps) {
  const { t } = useTranslation();
  const { baseUrl, pairingCode } = useDevice();
  const { appMode, deviceConnected } = useDeviceApi();
  const { showToast } = useToast();
  const { osPreset, dockPosition, dockMode, dockSize, dockAutoHide, dockMagnification } = useAppPreferences();
  const { windows, focusedWindowId, toggleFromDock, openSettingsSection } = useDesktopWindows();

  const [hoveredIndex, setHoveredIndex] = useState<number | null>(null);
  const [edgeRevealed, setEdgeRevealed] = useState(false);
  const [internalRestartOpen, setInternalRestartOpen] = useState(false);
  const [restarting, setRestarting] = useState(false);

  const restartOpen = restartConfirmOpen ?? internalRestartOpen;
  const setRestartOpen = onRestartConfirmOpenChange ?? setInternalRestartOpen;

  const ready = appMode === "ready" && deviceConnected;
  const dims = DOCK_SIZE_MAP[dockSize];
  const isVertical = dockPosition === "left" || dockPosition === "right";
  const isFloating = dockMode === "floating";
  const isWindowsBar = osPreset === "windows" && !isFloating && dockPosition === "bottom";
  const isUbuntuRail = osPreset === "ubuntu" && !isFloating && dockPosition === "left";
  const visible = !dockAutoHide || edgeRevealed;
  const tooltipPlacement = dockPosition === "left" ? "right" : dockPosition === "right" ? "left" : "top";

  const doRestart = async () => {
    if (!baseUrl?.trim() || !pairingCode?.trim()) return;
    setRestarting(true);
    const res = await systemApi.postRestart(baseUrl, pairingCode);
    setRestarting(false);
    setRestartOpen(false);
    if (res.ok) {
      setRestartPending();
      showToast(t("device.restartSent"), { variant: "success" });
    } else {
      showToast(translateApiError(t, res.error, "device.restartFail"), { variant: "error" });
    }
  };

  const hiddenTransform =
    dockPosition === "left"
      ? "translateX(calc(-100% - 20px))"
      : dockPosition === "right"
        ? "translateX(calc(100% + 20px))"
        : "translateY(calc(100% + 20px))";

  const dockContainerSx =
    isFloating || dockAutoHide
      ? {
          position: "fixed" as const,
          zIndex: 40,
          overflow: "visible" as const,
          ...(dockPosition === "bottom"
            ? { left: "50%", bottom: isFloating ? 12 : 0, transform: visible ? "translateX(-50%)" : `translateX(-50%) ${hiddenTransform}` }
            : dockPosition === "left"
              ? { left: isFloating ? 12 : 0, top: "50%", transform: visible ? "translateY(-50%)" : `translateY(-50%) ${hiddenTransform}` }
              : { right: isFloating ? 12 : 0, top: "50%", transform: visible ? "translateY(-50%)" : `translateY(-50%) ${hiddenTransform}` }),
          px: isVertical ? 0.9 : 1.25,
          py: isVertical ? 1.25 : 0.85,
          borderRadius: isFloating ? "22px" : 0,
          border: "1px solid var(--card-glass-border)",
          bgcolor: "var(--dock-glass)",
          boxShadow: "var(--card-glass-shadow)",
          backdropFilter: "blur(32px) saturate(185%)",
          WebkitBackdropFilter: "blur(32px) saturate(185%)",
          opacity: visible ? 1 : 0.01,
          pointerEvents: visible ? ("auto" as const) : ("none" as const),
          transition: "transform 220ms var(--ease-emphasized), opacity 180ms ease",
        }
      : {
          flexShrink: 0,
          position: "relative" as const,
          zIndex: 35,
          overflow: "visible" as const,
          display: "flex",
          flexDirection: isVertical ? ("column" as const) : ("row" as const),
          alignItems: "center",
          justifyContent: isWindowsBar || isUbuntuRail ? "space-between" : isVertical ? "center" : "center",
          minHeight: isWindowsBar ? 48 : undefined,
          px: isVertical ? 0.85 : 2,
          py: isVertical ? 1.5 : 0.55,
          ...SHELL_TASKBAR_CHROME_SX,
          ...(dockPosition === "bottom"
            ? { width: "100%", borderTop: "1px solid var(--form-outline-rest)" }
            : dockPosition === "left"
              ? { height: "100%", borderRight: "1px solid var(--form-outline-rest)" }
              : { height: "100%", borderLeft: "1px solid var(--form-outline-rest)" }),
        };

  const getMotionTransform = (index: number) => {
    if (!dockMagnification || hoveredIndex === null) return "none";
    const dist = Math.abs(index - hoveredIndex);
    if (dist >= DOCK_MAGNIFY_SCALE.length) return "none";
    const scale = DOCK_MAGNIFY_SCALE[dist];
    const shift = DOCK_MAGNIFY_SHIFT_PX[dist];
    if (dockPosition === "left") return `translateX(${shift}px) scale(${scale})`;
    if (dockPosition === "right") return `translateX(-${shift}px) scale(${scale})`;
    return `translateY(-${shift}px) scale(${scale})`;
  };

  const handleAppClick = (e: MouseEvent<HTMLElement>, app: DockAppItem) => {
    (e.currentTarget as HTMLElement).blur();
    setHoveredIndex(null);
    if (app.requiresReady && !ready) {
      showToast(t("device.connectFirst"), { variant: "warning" });
      openSettingsSection("connection");
      return;
    }
    toggleFromDock(app.id);
  };

  return (
    <>
      {dockAutoHide ? (
        <Box
          aria-hidden
          onMouseEnter={() => setEdgeRevealed(true)}
          sx={{
            position: "fixed",
            zIndex: 39,
            ...(dockPosition === "bottom"
              ? { left: 0, right: 0, bottom: 0, height: 14 }
              : dockPosition === "left"
                ? { left: 0, top: 34, bottom: 0, width: 14 }
                : { right: 0, top: 34, bottom: 0, width: 14 }),
          }}
        />
      ) : null}

      <Box
        component="nav"
        data-dock-container
        aria-label={t("nav.taskbar")}
        onMouseEnter={() => dockAutoHide && setEdgeRevealed(true)}
        onMouseLeave={() => {
          setHoveredIndex(null);
          if (dockAutoHide) setEdgeRevealed(false);
        }}
        sx={dockContainerSx}
      >
        {isWindowsBar ? <Box sx={{ minWidth: 210, display: { xs: "none", md: "block" } }} /> : null}

        <Stack direction={isVertical ? "column" : "row"} alignItems="center" spacing={0.75} sx={{ overflow: "visible" }}>
          {isWindowsBar ? (
            <WindowsStartButton buttonSize={dims.button} onRequestRestart={() => setRestartOpen(true)} />
          ) : null}
          {DOCK_APPS.map((app, index) => {
            const win = windows[app.id];
            const isOpen = win.open;
            const isFocused = focusedWindowId === app.id && !win.minimized;
            const disabled = Boolean(app.requiresReady && !ready);
            return (
              <Tooltip
                key={app.id}
                title={t(app.labelKey)}
                placement={tooltipPlacement}
                slotProps={{ popper: { modifiers: [{ name: "offset", options: { offset: [0, 12] } }] } }}
              >
                <IconButton
                  size="small"
                  data-dock-app={app.id}
                  onClick={(e) => handleAppClick(e, app)}
                  onMouseEnter={() => setHoveredIndex(index)}
                  aria-label={t(app.labelKey)}
                  sx={{
                    position: "relative",
                    overflow: "visible",
                    width: dims.button,
                    height: dims.button,
                    p: 0,
                    borderRadius: isWindowsBar ? "9px" : "13px",
                    bgcolor: isFocused ? "color-mix(in srgb, var(--window-group-surface) 75%, transparent)" : "transparent",
                    opacity: disabled ? 0.52 : 1,
                    transform: getMotionTransform(index),
                    transition: "transform 180ms var(--ease-emphasized), background-color 150ms ease",
                    "&:hover": { bgcolor: "color-mix(in srgb, var(--window-group-surface) 55%, transparent)" },
                  }}
                >
                  <Os3dIcon src={app.iconSrc} variant="dock" sx={{ width: dims.icon, height: dims.icon }} />
                  {isOpen ? (
                    <Box
                      aria-hidden
                      sx={{
                        position: "absolute",
                        ...(dockPosition === "left"
                          ? { left: -4, top: "50%", transform: "translateY(-50%)" }
                          : dockPosition === "right"
                            ? { right: -4, top: "50%", transform: "translateY(-50%)" }
                            : { bottom: isWindowsBar ? 1 : -3, left: "50%", transform: "translateX(-50%)" }),
                        width: isWindowsBar ? (isFocused ? 16 : 6) : 4.5,
                        height: isWindowsBar ? 3 : 4.5,
                        borderRadius: "999px",
                        bgcolor: isUbuntuRail ? "#e95420" : isFocused ? "var(--primary)" : "var(--text-secondary)",
                        transition: "width 160ms ease",
                      }}
                    />
                  ) : null}
                </IconButton>
              </Tooltip>
            );
          })}

          {deviceConnected && !isWindowsBar && !isUbuntuRail ? (
            <>
              <Box sx={{ width: isVertical ? "60%" : "1px", height: isVertical ? "1px" : 24, bgcolor: "var(--form-outline-rest)", flexShrink: 0 }} />
              <Tooltip
                title={t("device.restart")}
                placement={tooltipPlacement}
                slotProps={{ popper: { modifiers: [{ name: "offset", options: { offset: [0, 12] } }] } }}
              >
                <IconButton
                  size="small"
                  onClick={(e) => {
                    (e.currentTarget as HTMLElement).blur();
                    if (!restarting) setRestartOpen(true);
                  }}
                  onMouseEnter={() => setHoveredIndex(DOCK_APPS.length)}
                  aria-label={t("device.restart")}
                  sx={{
                    overflow: "visible",
                    width: dims.button,
                    height: dims.button,
                    p: 0,
                    borderRadius: "13px",
                    transform: getMotionTransform(DOCK_APPS.length),
                    transition: "transform 180ms var(--ease-emphasized), background-color 150ms ease",
                    "&:hover": { bgcolor: "color-mix(in srgb, var(--window-group-surface) 55%, transparent)" },
                  }}
                >
                  <Os3dIcon src={OS_ICON_SHELL.power} variant="dock" sx={{ width: dims.icon * 0.88, height: dims.icon * 0.88 }} />
                </IconButton>
              </Tooltip>
            </>
          ) : null}
        </Stack>

        {isWindowsBar ? <WindowsSystemTray /> : null}
        {isUbuntuRail && deviceConnected ? (
          <Tooltip title={t("device.restart")} placement="right">
            <IconButton
              size="small"
              onClick={() => !restarting && setRestartOpen(true)}
              aria-label={t("device.restart")}
              sx={{ width: dims.button, height: dims.button, borderRadius: "12px" }}
            >
              <Os3dIcon src={OS_ICON_SHELL.power} variant="dock" sx={{ width: dims.icon * 0.86, height: dims.icon * 0.86 }} />
            </IconButton>
          </Tooltip>
        ) : null}
      </Box>

      <ConfirmDialog
        open={restartOpen}
        onClose={() => setRestartOpen(false)}
        title={t("device.restartConfirmTitle")}
        description={t("device.restartConfirmDesc")}
        dialogIcon="restart"
        confirmLabel={t("device.restart")}
        onConfirm={doRestart}
        confirmDisabled={restarting}
        confirmColor="primary"
      />
    </>
  );
}
