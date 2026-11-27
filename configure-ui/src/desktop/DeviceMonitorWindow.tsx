import { Suspense, lazy, useMemo } from "react";
import Box from "@mui/material/Box";
import CircularProgress from "@mui/material/CircularProgress";
import { useTranslation } from "react-i18next";
import { Os3dIcon } from "../components/Os3dIcon";
import { OS_ICON_DASHBOARD, OS_ICON_NAV } from "../config/osIcons";
import { useDesktopWindows } from "./desktopWindowContext";
import { OsAppWindow } from "./OsAppWindow";
import { OsWindowSidebarList, type OsSidebarItem } from "./OsWindowSidebarList";
import type { MonitorSectionId } from "./windowTypes";

const DevicePage = lazy(() => import("../pages/DevicePage").then((m) => ({ default: m.DevicePage })));
const SystemLogsPage = lazy(() => import("../pages/SystemLogsPage").then((m) => ({ default: m.SystemLogsPage })));

export function DeviceMonitorWindow() {
  const { t } = useTranslation();
  const { monitorSection, openMonitorSection } = useDesktopWindows();

  const items = useMemo<OsSidebarItem<MonitorSectionId>[]>(
    () => [
      {
        id: "overview",
        label: t("settings.menuAboutDevice"),
        iconSrc: OS_ICON_DASHBOARD.deviceInfo,
      },
      {
        id: "logs",
        label: t("nav.systemLogs"),
        iconSrc: OS_ICON_NAV["/system-logs"],
      },
    ],
    [t],
  );

  const isLogs = monitorSection === "logs";

  return (
    <OsAppWindow
      windowId="monitor"
      icon={<Os3dIcon src={isLogs ? OS_ICON_NAV["/system-logs"] : OS_ICON_DASHBOARD.deviceInfo} sx={{ width: 18, height: 18 }} />}
      title={isLogs ? t("nav.systemLogs") : t("settings.menuAboutDevice")}
      defaultWidth="min(1140px, calc(100% - 36px))"
      defaultHeight="min(760px, calc(100% - 28px))"
      sidebar={
        <OsWindowSidebarList
          items={items}
          activeId={monitorSection === "logs" ? "logs" : "overview"}
          onSelect={openMonitorSection}
        />
      }
    >
      <Suspense fallback={<Box sx={{ flex: 1, display: "grid", placeItems: "center" }}><CircularProgress size={26} /></Box>}>
        {monitorSection === "logs" ? <SystemLogsPage /> : <DevicePage />}
      </Suspense>
    </OsAppWindow>
  );
}
