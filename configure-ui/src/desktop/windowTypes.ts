export type DesktopWindowId =
  | "settings"
  | "monitor"
  | "extensions"
  | "chat"
  | "flasher";

export type SettingsSectionId =
  | "connection"
  | "wifi"
  | "ai"
  | "channels"
  | "accounts"
  | "appearance"
  | "dock"
  | "display"
  | "buses"
  | "audio"
  | "gpio"
  | "i2c";

export type MonitorSectionId =
  | "overview"
  | "resources"
  | "telemetry"
  | "logs";

export type ExtensionsSectionId = "skills" | "tools";

export interface DesktopWindowState {
  id: DesktopWindowId;
  open: boolean;
  minimized: boolean;
  maximized: boolean;
  zIndex: number;
  offset: { x: number; y: number };
}

export const HARDWARE_SETTINGS_SECTIONS = new Set<SettingsSectionId>([
  "display",
  "buses",
  "audio",
  "gpio",
  "i2c",
]);

export const DEFAULT_WINDOW_OFFSETS: Record<DesktopWindowId, { x: number; y: number }> = {
  settings: { x: 0, y: 0 },
  monitor: { x: -24, y: -10 },
  extensions: { x: 28, y: 12 },
  chat: { x: 36, y: -6 },
  flasher: { x: 0, y: -12 },
};

export interface RouteWindowTarget {
  windowId: DesktopWindowId;
  settingsSection?: SettingsSectionId;
  monitorSection?: MonitorSectionId;
  extensionsSection?: ExtensionsSectionId;
}

export function resolveInitialRouteTarget(pathname: string): RouteWindowTarget {
  if (pathname.startsWith("/ai-config")) return { windowId: "settings", settingsSection: "ai" };
  if (pathname.startsWith("/channels-config")) return { windowId: "settings", settingsSection: "channels" };
  if (pathname.startsWith("/system-config")) return { windowId: "settings", settingsSection: "wifi" };
  if (pathname.startsWith("/accounts")) return { windowId: "settings", settingsSection: "accounts" };
  if (pathname.startsWith("/device-config/buses")) return { windowId: "settings", settingsSection: "buses" };
  if (pathname.startsWith("/device-config/audio")) return { windowId: "settings", settingsSection: "audio" };
  if (pathname.startsWith("/device-config/hardware")) return { windowId: "settings", settingsSection: "gpio" };
  if (pathname.startsWith("/device-config/i2c-sensors")) return { windowId: "settings", settingsSection: "i2c" };
  if (pathname.startsWith("/device-config")) return { windowId: "settings", settingsSection: "display" };
  if (pathname.startsWith("/skills")) return { windowId: "extensions", extensionsSection: "skills" };
  if (pathname.startsWith("/tools")) return { windowId: "extensions", extensionsSection: "tools" };
  if (pathname.startsWith("/system-logs")) return { windowId: "monitor", monitorSection: "logs" };
  return { windowId: "monitor", monitorSection: "overview" };
}

export function pathForSettingsSection(section: SettingsSectionId): string {
  switch (section) {
    case "ai": return "/ai-config";
    case "channels": return "/channels-config";
    case "wifi": return "/system-config";
    case "accounts": return "/accounts";
    case "display": return "/device-config/display";
    case "buses": return "/device-config/buses";
    case "audio": return "/device-config/audio";
    case "gpio": return "/device-config/hardware";
    case "i2c": return "/device-config/i2c-sensors";
    case "connection":
    case "appearance":
    case "dock":
    default:
      return "/device";
  }
}
