import { Suspense, lazy, useMemo } from "react";
import Box from "@mui/material/Box";
import CircularProgress from "@mui/material/CircularProgress";
import Typography from "@mui/material/Typography";
import { useTranslation } from "react-i18next";
import { BeetleIcon } from "../components/BeetleIcon";
import { Os3dIcon } from "../components/Os3dIcon";
import {
  OS_ICON_DASHBOARD,
  OS_ICON_DEVICE_CONFIG,
  OS_ICON_NAV,
  OS_ICON_PREFERENCES,
  OS_ICON_SHELL,
} from "../config/osIcons";
import { useDevice } from "../hooks/useDevice";
import { useDeviceApi } from "../hooks/useDeviceApi";
import { useToast } from "../hooks/useToast";
import { ConnectionSettingsPanel } from "./ConnectionSettingsPanel";
import { AppearanceSettingsPanel, DockDesktopSettingsPanel } from "./DesktopSettingsPanels";
import { useDesktopWindows } from "./desktopWindowContext";
import { OsAppWindow } from "./OsAppWindow";
import { OsWindowSidebarList, type OsSidebarItem } from "./OsWindowSidebarList";
import type { SettingsSectionId } from "./windowTypes";

const SystemConfigPage = lazy(() => import("../pages/SystemConfigPage").then((m) => ({ default: m.SystemConfigPage })));
const AIConfigPage = lazy(() => import("../pages/AIConfigPage").then((m) => ({ default: m.AIConfigPage })));
const ChannelsConfigPage = lazy(() => import("../pages/ChannelsConfigPage").then((m) => ({ default: m.ChannelsConfigPage })));
const AccountsPage = lazy(() => import("../pages/AccountsPage").then((m) => ({ default: m.AccountsPage })));
const DisplayConfigPanel = lazy(() => import("../pages/DisplayConfigPanel").then((m) => ({ default: m.DisplayConfigPanel })));
const BusesConfigPanel = lazy(() => import("../pages/BusConfigPanel").then((m) => ({ default: m.BusConfigPanel })));
const AudioConfigPanel = lazy(() => import("../pages/AudioConfigPanel").then((m) => ({ default: m.AudioConfigPanel })));
const HardwareGpioPanel = lazy(() => import("../pages/HardwareGpioPanel").then((m) => ({ default: m.HardwareGpioPanel })));
const I2cSensorsPanel = lazy(() => import("../pages/I2cSensorsPanel").then((m) => ({ default: m.I2cSensorsPanel })));

const LOCAL_SECTIONS = new Set<SettingsSectionId>(["connection", "appearance", "dock"]);

export function SystemSettingsWindow() {
  const { t } = useTranslation();
  const { baseUrl } = useDevice();
  const { appMode, deviceConnected } = useDeviceApi();
  const { showToast } = useToast();
  const { settingsSection, openSettingsSection } = useDesktopWindows();
  const ready = appMode === "ready" && deviceConnected;

  const sidebarItems = useMemo<OsSidebarItem<SettingsSectionId>[]>(
    () => [
      { id: "connection", label: t("device.pageTitle"), iconSrc: OS_ICON_DASHBOARD.connection, group: "net" },
      { id: "wifi", label: t("config.wifi"), iconSrc: OS_ICON_NAV["/system-config"], group: "net", disabled: !ready },
      { id: "appearance", label: t("settings.themeMode"), iconSrc: OS_ICON_PREFERENCES.themeMode, group: "desktop" },
      { id: "dock", label: t("settings.dockSection"), iconSrc: OS_ICON_SHELL.preferences, group: "desktop" },
      { id: "ai", label: t("nav.aiConfig"), iconSrc: OS_ICON_NAV["/ai-config"], group: "agent", disabled: !ready },
      { id: "channels", label: t("nav.channelsConfig"), iconSrc: OS_ICON_NAV["/channels-config"], group: "agent", disabled: !ready },
      { id: "accounts", label: t("nav.accounts"), iconSrc: OS_ICON_NAV["/accounts"], group: "agent", disabled: !ready },
      { id: "display", label: t("deviceConfig.tabDisplay"), iconSrc: OS_ICON_DEVICE_CONFIG.display, group: "hw", disabled: !ready },
      { id: "audio", label: t("deviceConfig.tabAudio"), iconSrc: OS_ICON_DEVICE_CONFIG.audio, group: "hw", disabled: !ready },
      { id: "buses", label: t("deviceConfig.tabBuses"), iconSrc: OS_ICON_DEVICE_CONFIG.buses, group: "hw", disabled: !ready },
      { id: "gpio", label: t("deviceConfig.tabGpioDevices"), iconSrc: OS_ICON_DEVICE_CONFIG.hardware, group: "hw", disabled: !ready },
      { id: "i2c", label: t("deviceConfig.tabI2cSensors"), iconSrc: OS_ICON_DEVICE_CONFIG.i2cSensors, group: "hw", disabled: !ready },
    ],
    [ready, t],
  );

  const handleSelect = (id: SettingsSectionId) => {
    if (!ready && !LOCAL_SECTIONS.has(id)) {
      showToast(t("device.connectFirst"), { variant: "warning" });
      openSettingsSection("connection");
      return;
    }
    openSettingsSection(id);
  };

  const activeSection: SettingsSectionId = !ready && !LOCAL_SECTIONS.has(settingsSection) ? "connection" : settingsSection;

  const deviceProfileCard = (
    <Box
      component="button"
      type="button"
      onClick={() => openSettingsSection("connection")}
      sx={{
        width: "100%",
        display: "flex",
        alignItems: "center",
        gap: 1.25,
        p: 1.1,
        border: "none",
        borderRadius: "12px",
        cursor: "pointer",
        textAlign: "left",
        font: "inherit",
        bgcolor: activeSection === "connection" ? "color-mix(in srgb, var(--primary) 12%, var(--window-group-surface))" : "transparent",
        "&:hover": { bgcolor: "color-mix(in srgb, var(--foreground) 5%, transparent)" },
      }}
    >
      <Box sx={{ width: 38, height: 38, borderRadius: "50%", bgcolor: "color-mix(in srgb, var(--primary) 14%, var(--card))", display: "grid", placeItems: "center", flexShrink: 0 }}>
        <BeetleIcon motion="idle" sx={{ width: 24, height: 24 }} />
      </Box>
      <Box sx={{ minWidth: 0, flex: 1 }}>
        <Typography noWrap sx={{ fontSize: "0.86rem", fontWeight: 700, color: "var(--text-primary)" }}>
          Beetle OS
        </Typography>
        <Typography noWrap sx={{ fontSize: "0.73rem", color: ready ? "var(--semantic-success)" : "var(--text-tertiary)", fontFamily: "var(--font-mono)" }}>
          {ready && baseUrl ? baseUrl.replace(/^https?:\/\//, "") : t("device.notConnected")}
        </Typography>
      </Box>
    </Box>
  );

  return (
    <OsAppWindow
      windowId="settings"
      icon={<Os3dIcon src={OS_ICON_NAV["/system-config"]} sx={{ width: 18, height: 18 }} />}
      title={t("nav.systemConfig")}
      defaultWidth="min(1040px, calc(100% - 40px))"
      defaultHeight="min(730px, calc(100% - 32px))"
      sidebar={
        <OsWindowSidebarList
          items={sidebarItems}
          activeId={activeSection}
          onSelect={handleSelect}
          searchable
          searchPlaceholder={t("settings.searchPlaceholder")}
          topCard={deviceProfileCard}
        />
      }
    >
      <Suspense fallback={<Box sx={{ flex: 1, display: "grid", placeItems: "center" }}><CircularProgress size={26} /></Box>}>
        {activeSection === "connection" ? <ConnectionSettingsPanel /> : null}
        {activeSection === "appearance" ? <AppearanceSettingsPanel /> : null}
        {activeSection === "dock" ? <DockDesktopSettingsPanel /> : null}
        {activeSection === "wifi" ? <SystemConfigPage /> : null}
        {activeSection === "ai" ? <AIConfigPage /> : null}
        {activeSection === "channels" ? <ChannelsConfigPage /> : null}
        {activeSection === "accounts" ? <AccountsPage /> : null}
        {activeSection === "display" ? <DisplayConfigPanel /> : null}
        {activeSection === "audio" ? <AudioConfigPanel /> : null}
        {activeSection === "buses" ? <BusesConfigPanel /> : null}
        {activeSection === "gpio" ? <HardwareGpioPanel /> : null}
        {activeSection === "i2c" ? <I2cSensorsPanel /> : null}
      </Suspense>
    </OsAppWindow>
  );
}
