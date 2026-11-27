import { useRef, type PointerEvent as ReactPointerEvent, type ReactNode } from "react";
import Box from "@mui/material/Box";
import Stack from "@mui/material/Stack";
import Typography from "@mui/material/Typography";
import { useTranslation } from "react-i18next";
import { useAppPreferences } from "../hooks/useAppPreferences";
import { useDesktopWindows } from "./desktopWindowContext";
import { OsTrafficLights } from "./OsTrafficLights";
import { useOsWindowMotion } from "./useOsWindowMotion";
import type { DesktopWindowId } from "./windowTypes";
import "./osWindowAnimations.css";

export interface OsAppWindowProps {
  windowId: DesktopWindowId;
  title: string;
  subtitle?: string;
  icon?: ReactNode;
  defaultWidth?: string;
  defaultHeight?: string;
  closeDisabled?: boolean;
  allowMaximize?: boolean;
  headerRight?: ReactNode;
  /** macOS 双栏窗口左侧通透磨砂侧栏内容（红绿灯自动内嵌在侧栏顶部） */
  sidebar?: ReactNode;
  children: ReactNode;
}

export function OsAppWindow({
  windowId,
  title,
  subtitle,
  icon,
  defaultWidth = "min(1080px, calc(100% - 36px))",
  defaultHeight = "min(740px, calc(100% - 28px))",
  closeDisabled = false,
  allowMaximize = true,
  headerRight,
  sidebar,
  children,
}: OsAppWindowProps) {
  const { t } = useTranslation();
  const { osPreset } = useAppPreferences();
  const {
    windows,
    focusedWindowId,
    focusWindow,
    closeWindow,
    minimizeWindow,
    toggleMaximizeWindow,
    moveWindow,
  } = useDesktopWindows();

  const win = windows[windowId];
  const focused = focusedWindowId === windowId;
  const isRightCaption = osPreset === "windows" || osPreset === "ubuntu";
  const windowRadius =
    osPreset === "windows" ? "10px" : osPreset === "ubuntu" ? "14px" : osPreset === "macos" ? "18px" : "22px";
  const dragRef = useRef<{ startX: number; startY: number; origX: number; origY: number } | null>(null);
  const {
    isMounted,
    isHiddenMinimized,
    isExiting,
    animationClassName,
    plateRef,
    shellRef,
  } = useOsWindowMotion(windowId, win.open, win.minimized, osPreset);

  if (!isMounted) return null;

  const handleDragStart = (e: ReactPointerEvent<HTMLElement>) => {
    if (win.maximized || e.button !== 0) return;
    const target = e.target as HTMLElement;
    if (target.closest("button, input, textarea, select, a, [role='button'], [data-app-scroll-region]")) return;
    focusWindow(windowId);
    dragRef.current = {
      startX: e.clientX,
      startY: e.clientY,
      origX: win.offset.x,
      origY: win.offset.y,
    };
    e.currentTarget.setPointerCapture(e.pointerId);
  };

  const handleDragMove = (e: ReactPointerEvent<HTMLElement>) => {
    const d = dragRef.current;
    if (!d) return;
    const nx = Math.max(-420, Math.min(420, d.origX + (e.clientX - d.startX)));
    const ny = Math.max(-240, Math.min(280, d.origY + (e.clientY - d.startY)));
    moveWindow(windowId, { x: nx, y: ny });
  };

  const handleDragEnd = (e: ReactPointerEvent<HTMLElement>) => {
    if (!dragRef.current) return;
    dragRef.current = null;
    if (e.currentTarget.hasPointerCapture(e.pointerId)) {
      e.currentTarget.releasePointerCapture(e.pointerId);
    }
  };

  const trafficNode = (
    <OsTrafficLights
      focused={focused}
      maximized={win.maximized}
      closeDisabled={closeDisabled}
      closeLabel={t("settings.windowClose")}
      minimizeLabel={t("settings.windowMinimize")}
      maximizeLabel={win.maximized ? t("settings.windowRestore") : t("settings.windowMaximize")}
      onClose={() => !closeDisabled && closeWindow(windowId)}
      onMinimize={() => minimizeWindow(windowId)}
      onToggleMaximize={allowMaximize ? () => toggleMaximizeWindow(windowId) : undefined}
    />
  );

  return (
    <Box
      ref={shellRef}
      role={isHiddenMinimized ? undefined : "region"}
      aria-hidden={isHiddenMinimized || undefined}
      data-os-window={windowId}
      aria-label={title}
      onPointerDownCapture={() => {
        if (!focused && !isExiting && !isHiddenMinimized) focusWindow(windowId);
      }}
      sx={{
        position: "absolute",
        zIndex: win.zIndex,
        visibility: isHiddenMinimized ? "hidden" : "visible",
        pointerEvents: isHiddenMinimized || isExiting ? "none" : "auto",
        ...(win.maximized
          ? { inset: 0, width: "100%", height: "100%" }
          : {
              left: "50%",
              top: "50%",
              width: { xs: "calc(100% - 16px)", md: defaultWidth },
              height: { xs: "calc(100% - 16px)", md: defaultHeight },
              transform: {
                xs: "translate(-50%, -50%)",
                md: `translate(calc(-50% + ${win.offset.x}px), calc(-50% + ${win.offset.y}px))`,
              },
            }),
      }}
    >
      <Box
        ref={plateRef}
        className={animationClassName || undefined}
        sx={{
          width: "100%",
          height: "100%",
          borderRadius: win.maximized ? 0 : windowRadius,
          display: "flex",
          flexDirection: sidebar && !isRightCaption ? { xs: "column", md: "row" } : "column",
          overflow: "hidden",
          border: win.maximized ? "none" : "1px solid var(--card-glass-border)",
          boxShadow: win.maximized
            ? "none"
            : focused
              ? "0 32px 72px -18px rgba(15, 23, 42, 0.22), 0 10px 26px -8px rgba(15, 23, 42, 0.1), inset 0 1px 0 rgba(255,255,255,0.9)"
              : "var(--card-glass-shadow)",
          transition: "box-shadow 180ms ease, border-radius 180ms ease",
          willChange: animationClassName ? "transform, opacity" : "auto",
        }}
      >
      {sidebar && !isRightCaption ? (
        <>
          <Box
            sx={{
              width: { xs: "100%", md: 242 },
              flexShrink: 0,
              display: "flex",
              flexDirection: "column",
              minHeight: 0,
              bgcolor: "var(--window-sidebar-glass)",
              backdropFilter: "blur(42px) saturate(185%)",
              WebkitBackdropFilter: "blur(42px) saturate(185%)",
              borderRight: { md: "1px solid var(--form-outline-rest)" },
              borderBottom: { xs: "1px solid var(--form-outline-rest)", md: "none" },
            }}
          >
            <Box
              onPointerDown={handleDragStart}
              onPointerMove={handleDragMove}
              onPointerUp={handleDragEnd}
              onDoubleClick={() => allowMaximize && toggleMaximizeWindow(windowId)}
              sx={{
                height: 48,
                px: 2.25,
                flexShrink: 0,
                display: "flex",
                alignItems: "center",
                justifyContent: "space-between",
                cursor: win.maximized ? "default" : "grab",
                userSelect: "none",
              }}
            >
              {trafficNode}
              <Typography sx={{ display: { xs: "inline", md: "none" }, fontSize: "0.86rem", fontWeight: 700 }}>
                {title}
              </Typography>
            </Box>
            <Box sx={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column", overflow: "hidden" }}>
              {sidebar}
            </Box>
          </Box>
          <Box
            onPointerDown={handleDragStart}
            onPointerMove={handleDragMove}
            onPointerUp={handleDragEnd}
            sx={{
              flex: 1,
              minWidth: 0,
              minHeight: 0,
              display: "flex",
              flexDirection: "column",
              overflow: "hidden",
              bgcolor: "var(--window-canvas-glass)",
              backdropFilter: "blur(32px) saturate(165%)",
              WebkitBackdropFilter: "blur(32px) saturate(165%)",
            }}
          >
            <Box sx={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column", overflow: "hidden" }}>
              {children}
            </Box>
          </Box>
        </>
      ) : (
        <Box
          sx={{
            flex: 1,
            minHeight: 0,
            display: "flex",
            flexDirection: "column",
            overflow: "hidden",
            bgcolor: "var(--window-canvas-glass)",
            backdropFilter: "blur(36px) saturate(175%)",
            WebkitBackdropFilter: "blur(36px) saturate(175%)",
          }}
        >
          <Box
            onPointerDown={handleDragStart}
            onPointerMove={handleDragMove}
            onPointerUp={handleDragEnd}
            onDoubleClick={() => allowMaximize && toggleMaximizeWindow(windowId)}
            sx={{
              height: isRightCaption ? 42 : 46,
              pl: 2,
              pr: osPreset === "windows" ? 1 : 2,
              flexShrink: 0,
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 1.5,
              borderBottom: "1px solid var(--form-outline-rest)",
              bgcolor: "color-mix(in srgb, var(--window-sidebar-glass) 65%, transparent)",
              cursor: win.maximized ? "default" : "grab",
              userSelect: "none",
            }}
          >
            <Stack direction="row" spacing={1.25} alignItems="center" sx={{ minWidth: 0, flex: 1 }}>
              {!isRightCaption ? trafficNode : null}
              {icon ? <Box sx={{ display: "inline-flex", flexShrink: 0 }}>{icon}</Box> : null}
              <Box sx={{ minWidth: 0, display: "flex", alignItems: "baseline", gap: 1 }}>
                <Typography noWrap sx={{ fontSize: "0.86rem", fontWeight: 700, color: "var(--text-primary)" }}>
                  {title}
                </Typography>
                {subtitle ? (
                  <Typography noWrap sx={{ fontSize: "0.75rem", color: "var(--text-tertiary)" }}>
                    {subtitle}
                  </Typography>
                ) : null}
              </Box>
            </Stack>
            <Stack direction="row" spacing={1} alignItems="center" sx={{ flexShrink: 0 }}>
              {headerRight ? <Box sx={{ flexShrink: 0 }}>{headerRight}</Box> : null}
              {isRightCaption ? trafficNode : null}
            </Stack>
          </Box>
          {sidebar ? (
            <Box sx={{ flex: 1, minHeight: 0, display: "flex", flexDirection: { xs: "column", md: "row" }, overflow: "hidden" }}>
              <Box
                sx={{
                  width: { xs: "100%", md: 236 },
                  pt: 1.25,
                  flexShrink: 0,
                  display: "flex",
                  flexDirection: "column",
                  minHeight: 0,
                  bgcolor: "var(--window-sidebar-glass)",
                  borderRight: { md: "1px solid var(--form-outline-rest)" },
                  borderBottom: { xs: "1px solid var(--form-outline-rest)", md: "none" },
                }}
              >
                {sidebar}
              </Box>
              <Box sx={{ flex: 1, minWidth: 0, minHeight: 0, display: "flex", flexDirection: "column", overflow: "hidden" }}>
                {children}
              </Box>
            </Box>
          ) : (
            <Box sx={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column", overflow: "hidden" }}>
              {children}
            </Box>
          )}
        </Box>
      )}
      </Box>
    </Box>
  );
}
