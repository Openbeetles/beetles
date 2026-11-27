import { createContext, useContext } from "react";
import type {
  DesktopWindowId,
  DesktopWindowState,
  ExtensionsSectionId,
  MonitorSectionId,
  SettingsSectionId,
} from "./windowTypes";

export interface DesktopWindowManagerValue {
  windows: Record<DesktopWindowId, DesktopWindowState>;
  focusedWindowId: DesktopWindowId | null;
  settingsSection: SettingsSectionId;
  monitorSection: MonitorSectionId;
  extensionsSection: ExtensionsSectionId;
  openWindow: (id: DesktopWindowId) => void;
  closeWindow: (id: DesktopWindowId) => void;
  minimizeWindow: (id: DesktopWindowId) => void;
  toggleMaximizeWindow: (id: DesktopWindowId) => void;
  focusWindow: (id: DesktopWindowId) => void;
  toggleFromDock: (id: DesktopWindowId) => void;
  moveWindow: (id: DesktopWindowId, offset: { x: number; y: number }) => void;
  openSettingsSection: (section: SettingsSectionId) => void;
  openMonitorSection: (section: MonitorSectionId) => void;
  openExtensionsSection: (section: ExtensionsSectionId) => void;
  pendingChatPrompt: string | null;
  launchChatWithPrompt: (prompt: string) => void;
  clearPendingChatPrompt: () => void;
}

export const DesktopWindowContext = createContext<DesktopWindowManagerValue | null>(null);

export function useDesktopWindows(): DesktopWindowManagerValue {
  const ctx = useContext(DesktopWindowContext);
  if (!ctx) throw new Error("useDesktopWindows must be used within DesktopWindowProvider");
  return ctx;
}
