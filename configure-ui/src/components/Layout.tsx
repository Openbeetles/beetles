import { useContext, useEffect, useState } from "react";
import Box from "@mui/material/Box";
import CircularProgress from "@mui/material/CircularProgress";
import Typography from "@mui/material/Typography";
import { useTranslation } from "react-i18next";
import { ChatDialog } from "./ChatDialog";
import { FirmwareFlashDialog } from "./FirmwareFlashDialog";
import { Taskbar } from "./Taskbar";
import { TopBar } from "./TopBar";
import { UnsavedContext } from "../contexts/UnsavedContext";
import { DesktopContextMenu } from "../desktop/DesktopContextMenu";
import { DesktopSpotlightBar } from "../desktop/DesktopSpotlightBar";
import { DesktopWidgets } from "../desktop/DesktopWidgets";
import { DesktopWindowProvider } from "../desktop/DesktopWindowManager";
import { useDesktopWindows } from "../desktop/desktopWindowContext";
import { DeviceMonitorWindow } from "../desktop/DeviceMonitorWindow";
import { ExtensionsWindow } from "../desktop/ExtensionsWindow";
import { SystemSettingsWindow } from "../desktop/SystemSettingsWindow";
import type { DockSize } from "../contexts/appPreferencesContext";
import { useAppPreferences } from "../hooks/useAppPreferences";
import { useDevice } from "../hooks/useDevice";
import { useDeviceApi } from "../hooks/useDeviceApi";
import { useToast } from "../hooks/useToast";
import {
  consumeReconnectedAfterRestart,
  consumeRestartTimeout,
  useDeviceConnected,
  useRestartPhase,
} from "../store/deviceStatusStore";

const FLOATING_CLEARANCE_BY_SIZE: Record<DockSize, number> = {
  compact: 68,
  standard: 78,
  large: 86,
};

function DesktopWorkspaceInner() {
  const { t } = useTranslation();
  const { dirty } = useContext(UnsavedContext);
  const { baseUrl, pairingCode } = useDevice();
  const { appMode } = useDeviceApi();
  const { osPreset, dockPosition, dockMode, dockSize, dockAutoHide, reducedAtmosphere } = useAppPreferences();
  const { showToast } = useToast();
  const deviceConnected = useDeviceConnected();
  const restartPhase = useRestartPhase();
  const {
    windows,
    openWindow,
    closeWindow,
    minimizeWindow,
    pendingChatPrompt,
    clearPendingChatPrompt,
  } = useDesktopWindows();
  const [restartConfirmOpen, setRestartConfirmOpen] = useState(false);
  const [contextMenuPos, setContextMenuPos] = useState<{ top: number; left: number } | null>(null);

  const showRestartBanner = restartPhase !== "idle";
  const hasSavedCredentials = Boolean(baseUrl?.trim() && pairingCode?.trim());
  const sessionRestoring =
    hasSavedCredentials &&
    (appMode === "probing" || (deviceConnected && appMode === "unlock"));

  useEffect(() => {
    if (!dirty) return;
    const onBeforeUnload = (e: BeforeUnloadEvent) => e.preventDefault();
    window.addEventListener("beforeunload", onBeforeUnload);
    return () => window.removeEventListener("beforeunload", onBeforeUnload);
  }, [dirty]);

  useEffect(() => {
    const onOpenFlasher = () => openWindow("flasher");
    window.addEventListener("beetle-os:open-flasher", onOpenFlasher);
    return () => window.removeEventListener("beetle-os:open-flasher", onOpenFlasher);
  }, [openWindow]);

  useEffect(() => {
    if (consumeReconnectedAfterRestart()) showToast(t("device.restartComplete"), { variant: "success" });
    if (consumeRestartTimeout()) showToast(t("device.restartTimeout"), { variant: "error" });
  }, [restartPhase, showToast, t]);

  const isDockedHorizontal = dockMode === "docked" && !dockAutoHide && (dockPosition === "left" || dockPosition === "right");
  const reserveFloating = dockMode === "floating" && !dockAutoHide;
  const clearance = FLOATING_CLEARANCE_BY_SIZE[dockSize];

  const taskbarNode = (
    <Taskbar
      restartConfirmOpen={restartConfirmOpen}
      onRestartConfirmOpenChange={setRestartConfirmOpen}
    />
  );

  const wallpaperGradients =
    osPreset === "windows"
      ? [
          "radial-gradient(circle at 50% 42%, rgba(56, 189, 248, 0.22) 0%, transparent 45%)",
          "radial-gradient(circle at 22% 76%, rgba(37, 99, 235, 0.16) 0%, transparent 44%)",
          "radial-gradient(circle at 82% 22%, rgba(99, 102, 241, 0.14) 0%, transparent 38%)",
        ]
      : osPreset === "ubuntu"
        ? [
            "radial-gradient(circle at 18% 16%, rgba(233, 84, 32, 0.18) 0%, transparent 44%)",
            "radial-gradient(circle at 82% 24%, rgba(119, 33, 111, 0.20) 0%, transparent 46%)",
            "radial-gradient(circle at 50% 88%, rgba(234, 88, 12, 0.12) 0%, transparent 40%)",
          ]
        : osPreset === "macos"
          ? [
              "radial-gradient(circle at 20% 14%, rgba(59, 130, 246, 0.18) 0%, transparent 44%)",
              "radial-gradient(circle at 84% 20%, rgba(14, 165, 233, 0.15) 0%, transparent 38%)",
              "radial-gradient(circle at 50% 86%, rgba(99, 102, 241, 0.12) 0%, transparent 40%)",
            ]
          : [
              "radial-gradient(circle at 16% 12%, color-mix(in srgb, var(--primary) 16%, transparent) 0%, transparent 42%)",
              "radial-gradient(circle at 84% 18%, color-mix(in srgb, var(--accent) 14%, transparent) 0%, transparent 36%)",
              "radial-gradient(circle at 50% 88%, color-mix(in srgb, var(--primary) 10%, transparent) 0%, transparent 38%)",
            ];

  return (
    <Box
      sx={{
        position: "relative",
        isolation: "isolate",
        display: "flex",
        flexDirection: "column",
        height: "100vh",
        overflow: "hidden",
        backgroundColor: "transparent",
        ...(reducedAtmosphere
          ? {}
          : {
              "&::before": {
                content: '""',
                position: "absolute",
                inset: 0,
                zIndex: 0,
                pointerEvents: "none",
                backgroundImage: wallpaperGradients.join(", "),
              },
            }),
      }}
    >
      {showRestartBanner ? (
        <Box role="status" sx={{ position: "fixed", inset: 0, zIndex: 1200, display: "grid", placeItems: "center", bgcolor: "color-mix(in srgb, var(--foreground) 12%, transparent)", backdropFilter: "blur(var(--overlay-backdrop-blur))" }}>
          <Box sx={{ px: 3, py: 2, borderRadius: "var(--radius-card)", border: "1px solid var(--card-glass-border)", bgcolor: "var(--dialog-glass)", boxShadow: "var(--card-glass-shadow)" }}>
            <Typography sx={{ fontWeight: 600, fontSize: "var(--font-size-body-sm)" }}>
              {restartPhase === "pending" ? t("device.restartPhasePending") : t("device.restartPhaseRestarting")}
            </Typography>
          </Box>
        </Box>
      ) : null}

      {osPreset !== "windows" ? (
        <Box sx={{ position: "relative", zIndex: 50 }}>
          <TopBar onRequestRestart={() => setRestartConfirmOpen(true)} />
        </Box>
      ) : null}

      <Box sx={{ flex: 1, minHeight: 0, minWidth: 0, display: "flex", flexDirection: isDockedHorizontal ? "row" : "column", overflow: "hidden", position: "relative", zIndex: 1 }}>
        {isDockedHorizontal && dockPosition === "left" ? taskbarNode : null}

        <Box
          component="main"
          data-main-surface
          onContextMenu={(e) => {
            const target = e.target as HTMLElement;
            if (target.closest("[data-os-window], button, input, textarea, select, a, [role='dialog']")) {
              return;
            }
            e.preventDefault();
            setContextMenuPos({ top: e.clientY + 2, left: e.clientX + 2 });
          }}
          sx={{
            position: "relative",
            flex: 1,
            minHeight: 0,
            minWidth: 0,
            overflow: "hidden",
            pb: reserveFloating && dockPosition === "bottom" ? `${clearance}px` : 0,
            pl: reserveFloating && dockPosition === "left" ? { xs: 0, md: `${clearance}px` } : 0,
            pr: reserveFloating && dockPosition === "right" ? { xs: 0, md: `${clearance}px` } : 0,
          }}
        >
          <DesktopWidgets />
          <DesktopSpotlightBar />
          <DesktopContextMenu position={contextMenuPos} onClose={() => setContextMenuPos(null)} />

          {sessionRestoring ? (
            <Box sx={{ position: "absolute", inset: 0, display: "grid", placeItems: "center", zIndex: 5 }}>
              <CircularProgress size={28} />
            </Box>
          ) : (
            <Box sx={{ position: "relative", width: "100%", height: "100%" }}>
              <SystemSettingsWindow />
              <DeviceMonitorWindow />
              <ExtensionsWindow />
              <ChatDialog
                windowMode
                open={windows.chat.open && !windows.chat.minimized}
                onClose={() => closeWindow("chat")}
                onMinimize={() => minimizeWindow("chat")}
                pendingPrompt={pendingChatPrompt}
                onPendingPromptConsumed={clearPendingChatPrompt}
              />
              <FirmwareFlashDialog
                windowMode
                open={windows.flasher.open && !windows.flasher.minimized}
                onClose={() => closeWindow("flasher")}
              />
            </Box>
          )}
        </Box>

        {isDockedHorizontal && dockPosition === "right" ? taskbarNode : null}
        {!isDockedHorizontal ? taskbarNode : null}
      </Box>
    </Box>
  );
}

export function Layout() {
  return (
    <DesktopWindowProvider>
      <DesktopWorkspaceInner />
    </DesktopWindowProvider>
  );
}
