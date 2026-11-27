import { Suspense, lazy, useMemo } from "react";
import Box from "@mui/material/Box";
import CircularProgress from "@mui/material/CircularProgress";
import { useTranslation } from "react-i18next";
import { Os3dIcon } from "../components/Os3dIcon";
import { OS_ICON_NAV } from "../config/osIcons";
import { useDesktopWindows } from "./desktopWindowContext";
import { OsAppWindow } from "./OsAppWindow";
import { OsWindowSidebarList, type OsSidebarItem } from "./OsWindowSidebarList";
import type { ExtensionsSectionId } from "./windowTypes";

const SkillsPage = lazy(() => import("../pages/SkillsPage").then((m) => ({ default: m.SkillsPage })));
const ToolsPage = lazy(() => import("../pages/ToolsPage").then((m) => ({ default: m.ToolsPage })));

export function ExtensionsWindow() {
  const { t } = useTranslation();
  const { extensionsSection, openExtensionsSection } = useDesktopWindows();

  const items = useMemo<OsSidebarItem<ExtensionsSectionId>[]>(
    () => [
      {
        id: "skills",
        label: t("nav.skills"),
        iconSrc: OS_ICON_NAV["/skills"],
      },
      {
        id: "tools",
        label: t("nav.tools"),
        iconSrc: OS_ICON_NAV["/tools"],
      },
    ],
    [t],
  );

  const isTools = extensionsSection === "tools";

  return (
    <OsAppWindow
      windowId="extensions"
      icon={<Os3dIcon src={isTools ? OS_ICON_NAV["/tools"] : OS_ICON_NAV["/skills"]} sx={{ width: 18, height: 18 }} />}
      title={isTools ? t("nav.tools") : t("nav.skills")}
      defaultWidth="min(1040px, calc(100% - 40px))"
      defaultHeight="min(720px, calc(100% - 32px))"
      sidebar={
        <OsWindowSidebarList
          items={items}
          activeId={extensionsSection}
          onSelect={openExtensionsSection}
        />
      }
    >
      <Suspense fallback={<Box sx={{ flex: 1, display: "grid", placeItems: "center" }}><CircularProgress size={26} /></Box>}>
        {extensionsSection === "tools" ? <ToolsPage /> : <SkillsPage />}
      </Suspense>
    </OsAppWindow>
  );
}
