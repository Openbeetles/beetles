import {
  useCallback,
  useContext,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { useLocation } from "react-router-dom";
import { useTranslation } from "react-i18next";
import { ConfirmDialog } from "../components/ConfirmDialog";
import { UnsavedContext } from "../contexts/UnsavedContext";
import { useDeviceApi } from "../hooks/useDeviceApi";
import {
  DesktopWindowContext,
  type DesktopWindowManagerValue,
} from "./desktopWindowContext";
import {
  DEFAULT_WINDOW_OFFSETS,
  HARDWARE_SETTINGS_SECTIONS,
  pathForSettingsSection,
  resolveInitialRouteTarget,
  type DesktopWindowId,
  type DesktopWindowState,
  type ExtensionsSectionId,
  type MonitorSectionId,
  type SettingsSectionId,
} from "./windowTypes";

export function DesktopWindowProvider({ children }: { children: ReactNode }) {
  const { t } = useTranslation();
  const location = useLocation();
  const { appMode } = useDeviceApi();
  const { dirty, clearAllDirty } = useContext(UnsavedContext);
  const initial = useMemo(() => resolveInitialRouteTarget(location.pathname), [location.pathname]);
  const zCounterRef = useRef(20);
  const hardwareAckedRef = useRef(false);

  const [windows, setWindows] = useState<Record<DesktopWindowId, DesktopWindowState>>(() => {
    const startId: DesktopWindowId = appMode === "ready" ? initial.windowId : "settings";
    return {
      settings: { id: "settings", open: startId === "settings", minimized: false, maximized: false, zIndex: startId === "settings" ? 12 : 10, offset: DEFAULT_WINDOW_OFFSETS.settings },
      monitor: { id: "monitor", open: startId === "monitor", minimized: false, maximized: false, zIndex: startId === "monitor" ? 12 : 11, offset: DEFAULT_WINDOW_OFFSETS.monitor },
      extensions: { id: "extensions", open: startId === "extensions", minimized: false, maximized: false, zIndex: startId === "extensions" ? 12 : 10, offset: DEFAULT_WINDOW_OFFSETS.extensions },
      chat: { id: "chat", open: false, minimized: false, maximized: false, zIndex: 10, offset: DEFAULT_WINDOW_OFFSETS.chat },
      flasher: { id: "flasher", open: false, minimized: false, maximized: false, zIndex: 10, offset: DEFAULT_WINDOW_OFFSETS.flasher },
    };
  });

  const [settingsSection, setSettingsSection] = useState<SettingsSectionId>(
    appMode === "ready" ? (initial.settingsSection ?? "connection") : "connection",
  );
  const [monitorSection, setMonitorSection] = useState<MonitorSectionId>(initial.monitorSection ?? "overview");
  const [extensionsSection, setExtensionsSection] = useState<ExtensionsSectionId>(initial.extensionsSection ?? "skills");
  const [pendingAction, setPendingAction] = useState<(() => void) | null>(null);
  const [pendingHwSection, setPendingHwSection] = useState<SettingsSectionId | null>(null);
  const [pendingChatPrompt, setPendingChatPrompt] = useState<string | null>(null);

  const guardDirty = useCallback((action: () => void) => {
    if (!dirty) {
      action();
      return;
    }
    setPendingAction(() => action);
  }, [dirty]);

  const bringToFront = useCallback((id: DesktopWindowId) => {
    zCounterRef.current += 1;
    const nextZ = zCounterRef.current;
    setWindows((prev) => ({
      ...prev,
      [id]: { ...prev[id], open: true, minimized: false, zIndex: nextZ },
    }));
  }, []);

  const focusWindow = useCallback((id: DesktopWindowId) => {
    zCounterRef.current += 1;
    const nextZ = zCounterRef.current;
    setWindows((prev) => (prev[id].open ? { ...prev, [id]: { ...prev[id], zIndex: nextZ } } : prev));
  }, []);

  const openWindow = useCallback((id: DesktopWindowId) => bringToFront(id), [bringToFront]);

  const closeWindow = useCallback((id: DesktopWindowId) => {
    const run = () => setWindows((prev) => ({ ...prev, [id]: { ...prev[id], open: false, minimized: false } }));
    if (id === "settings") guardDirty(run);
    else run();
  }, [guardDirty]);

  const minimizeWindow = useCallback((id: DesktopWindowId) => {
    setWindows((prev) => ({ ...prev, [id]: { ...prev[id], minimized: true } }));
  }, []);

  const toggleMaximizeWindow = useCallback((id: DesktopWindowId) => {
    zCounterRef.current += 1;
    const nextZ = zCounterRef.current;
    setWindows((prev) => ({ ...prev, [id]: { ...prev[id], maximized: !prev[id].maximized, zIndex: nextZ } }));
  }, []);

  const moveWindow = useCallback((id: DesktopWindowId, offset: { x: number; y: number }) => {
    setWindows((prev) => ({ ...prev, [id]: { ...prev[id], offset } }));
  }, []);

  const focusedWindowId = useMemo<DesktopWindowId | null>(() => {
    const visible = (Object.values(windows) as DesktopWindowState[]).filter((w) => w.open && !w.minimized);
    if (visible.length === 0) return null;
    return visible.reduce((top, cur) => (cur.zIndex > top.zIndex ? cur : top)).id;
  }, [windows]);

  const toggleFromDock = useCallback((id: DesktopWindowId) => {
    const w = windows[id];
    if (!w.open || w.minimized) {
      bringToFront(id);
      return;
    }
    if (focusedWindowId === id) {
      minimizeWindow(id);
      return;
    }
    bringToFront(id);
  }, [bringToFront, focusedWindowId, minimizeWindow, windows]);

  const applySettingsSection = useCallback((section: SettingsSectionId) => {
    setSettingsSection(section);
    bringToFront("settings");
    globalThis.history.replaceState(null, "", pathForSettingsSection(section));
  }, [bringToFront]);

  const openSettingsSection = useCallback((section: SettingsSectionId) => {
    guardDirty(() => {
      if (HARDWARE_SETTINGS_SECTIONS.has(section) && !hardwareAckedRef.current) {
        setPendingHwSection(section);
        bringToFront("settings");
        return;
      }
      applySettingsSection(section);
    });
  }, [applySettingsSection, bringToFront, guardDirty]);

  const openMonitorSection = useCallback((section: MonitorSectionId) => {
    setMonitorSection(section);
    bringToFront("monitor");
    globalThis.history.replaceState(null, "", section === "logs" ? "/system-logs" : "/device");
  }, [bringToFront]);

  const openExtensionsSection = useCallback((section: ExtensionsSectionId) => {
    setExtensionsSection(section);
    bringToFront("extensions");
    globalThis.history.replaceState(null, "", section === "skills" ? "/skills" : "/tools");
  }, [bringToFront]);

  const launchChatWithPrompt = useCallback((prompt: string) => {
    const trimmed = prompt.trim();
    if (!trimmed) return;
    setPendingChatPrompt(trimmed);
    bringToFront("chat");
  }, [bringToFront]);

  const clearPendingChatPrompt = useCallback(() => {
    setPendingChatPrompt(null);
  }, []);

  const value = useMemo<DesktopWindowManagerValue>(() => ({
    windows, focusedWindowId, settingsSection, monitorSection, extensionsSection,
    openWindow, closeWindow, minimizeWindow, toggleMaximizeWindow, focusWindow,
    toggleFromDock, moveWindow, openSettingsSection, openMonitorSection, openExtensionsSection,
    pendingChatPrompt, launchChatWithPrompt, clearPendingChatPrompt,
  }), [
    windows, focusedWindowId, settingsSection, monitorSection, extensionsSection,
    openWindow, closeWindow, minimizeWindow, toggleMaximizeWindow, focusWindow,
    toggleFromDock, moveWindow, openSettingsSection, openMonitorSection, openExtensionsSection,
    pendingChatPrompt, launchChatWithPrompt, clearPendingChatPrompt,
  ]);

  return (
    <DesktopWindowContext.Provider value={value}>
      {children}
      <ConfirmDialog
        open={pendingAction != null}
        onClose={() => setPendingAction(null)}
        title={t("common.unsavedLeaveTitle")}
        description={t("common.unsavedLeaveDesc")}
        dialogIcon="unsavedChanges"
        confirmColor="error"
        confirmLabel={t("common.discardChanges")}
        onConfirm={() => {
          clearAllDirty();
          const act = pendingAction;
          setPendingAction(null);
          act?.();
        }}
      />
      <ConfirmDialog
        open={pendingHwSection != null}
        onClose={() => setPendingHwSection(null)}
        requireExplicitAction
        wide
        title={t("deviceConfig.disclaimerTitle")}
        description={t("deviceConfig.disclaimerDesc")}
        dialogIcon="warning"
        confirmColor="error"
        cancelLabel={t("deviceConfig.disclaimerLeave")}
        confirmLabel={t("deviceConfig.disclaimerContinue")}
        onConfirm={() => {
          hardwareAckedRef.current = true;
          const next = pendingHwSection;
          setPendingHwSection(null);
          if (next) applySettingsSection(next);
        }}
      />
    </DesktopWindowContext.Provider>
  );
}
