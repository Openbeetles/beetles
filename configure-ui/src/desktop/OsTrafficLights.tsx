import type { ReactNode } from "react";
import Box from "@mui/material/Box";
import Stack from "@mui/material/Stack";
import Tooltip from "@mui/material/Tooltip";
import { useAppPreferences } from "../hooks/useAppPreferences";

export interface OsTrafficLightsProps {
  focused?: boolean;
  maximized?: boolean;
  closeLabel?: string;
  minimizeLabel?: string;
  maximizeLabel?: string;
  closeDisabled?: boolean;
  onClose: () => void;
  onMinimize?: () => void;
  onToggleMaximize?: () => void;
}

function TrafficDot({
  label,
  activeColor,
  focused,
  disabled = false,
  onClick,
  children,
}: {
  label: string;
  activeColor: string;
  focused: boolean;
  disabled?: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <Tooltip title={disabled ? "" : label}>
      <Box
        component="button"
        type="button"
        aria-label={label}
        disabled={disabled}
        onPointerDown={(e) => e.stopPropagation()}
        onClick={(e) => {
          e.stopPropagation();
          onClick();
        }}
        sx={{
          width: 13,
          height: 13,
          p: 0,
          borderRadius: "50%",
          border: "1px solid rgba(0, 0, 0, 0.12)",
          bgcolor: focused ? activeColor : "color-mix(in srgb, var(--foreground) 16%, transparent)",
          cursor: disabled ? "not-allowed" : "pointer",
          opacity: disabled ? 0.4 : 1,
          appearance: "none",
          display: "inline-flex",
          alignItems: "center",
          justifyContent: "center",
          color: "rgba(0, 0, 0, 0.68)",
          lineHeight: 1,
          transition: "background-color 140ms ease, transform 100ms ease",
          ".os-traffic-group:hover &:not(:disabled)": {
            bgcolor: activeColor,
          },
          "&:active:not(:disabled)": { transform: "scale(0.92)" },
        }}
      >
        <Box
          component="svg"
          viewBox="0 0 14 14"
          className="os-traffic-glyph"
          sx={{
            width: 10,
            height: 10,
            opacity: 0,
            transition: "opacity 120ms ease",
            "& path": {
              fill: "none",
              stroke: "currentColor",
              strokeWidth: 1.9,
              strokeLinecap: "round",
            },
          }}
        >
          {children}
        </Box>
      </Box>
    </Tooltip>
  );
}

export function OsTrafficLights({
  focused = true,
  maximized = false,
  closeLabel = "Close",
  minimizeLabel = "Minimize",
  maximizeLabel = "Zoom",
  closeDisabled = false,
  onClose,
  onMinimize,
  onToggleMaximize,
}: OsTrafficLightsProps) {
  const { osPreset } = useAppPreferences();

  if (osPreset === "windows") {
    const winBtnSx = {
      width: 36,
      height: 28,
      p: 0,
      border: "none",
      borderRadius: "6px",
      bgcolor: "transparent",
      color: focused ? "var(--text-primary)" : "var(--text-tertiary)",
      display: "inline-flex",
      alignItems: "center",
      justifyContent: "center",
      cursor: "pointer",
      appearance: "none",
      transition: "background-color 120ms ease, color 120ms ease",
      "&:hover:not(:disabled)": {
        bgcolor: "color-mix(in srgb, var(--foreground) 8%, transparent)",
      },
    } as const;
    return (
      <Stack direction="row" spacing={0.25} alignItems="center" sx={{ flexShrink: 0 }} onPointerDown={(e) => e.stopPropagation()}>
        {onMinimize ? (
          <Tooltip title={minimizeLabel}>
            <Box component="button" type="button" aria-label={minimizeLabel} onClick={onMinimize} sx={winBtnSx}>
              <svg viewBox="0 0 12 12" width="11" height="11"><path d="M2 6h8" stroke="currentColor" strokeWidth="1.2" /></svg>
            </Box>
          </Tooltip>
        ) : null}
        {onToggleMaximize ? (
          <Tooltip title={maximizeLabel}>
            <Box component="button" type="button" aria-label={maximizeLabel} onClick={onToggleMaximize} sx={winBtnSx}>
              {maximized ? (
                <svg viewBox="0 0 12 12" width="11" height="11"><rect x="2.2" y="3.6" width="6.2" height="6.2" rx="0.8" fill="none" stroke="currentColor" strokeWidth="1.15" /><path d="M4.2 3.6V2.3h5.5v5.5H8.4" fill="none" stroke="currentColor" strokeWidth="1.15" /></svg>
              ) : (
                <svg viewBox="0 0 12 12" width="11" height="11"><rect x="2.3" y="2.3" width="7.4" height="7.4" rx="1" fill="none" stroke="currentColor" strokeWidth="1.2" /></svg>
              )}
            </Box>
          </Tooltip>
        ) : null}
        <Tooltip title={closeDisabled ? "" : closeLabel}>
          <Box
            component="button"
            type="button"
            aria-label={closeLabel}
            disabled={closeDisabled}
            onClick={onClose}
            sx={{
              ...winBtnSx,
              opacity: closeDisabled ? 0.4 : 1,
              cursor: closeDisabled ? "not-allowed" : "pointer",
              "&:hover:not(:disabled)": { bgcolor: "#e81123", color: "#ffffff" },
            }}
          >
            <svg viewBox="0 0 12 12" width="11" height="11"><path d="M2.5 2.5l7 7M9.5 2.5l-7 7" stroke="currentColor" strokeWidth="1.25" strokeLinecap="round" /></svg>
          </Box>
        </Tooltip>
      </Stack>
    );
  }

  if (osPreset === "ubuntu") {
    const ubuntuBtnSx = {
      width: 22,
      height: 22,
      p: 0,
      border: "none",
      borderRadius: "50%",
      bgcolor: "color-mix(in srgb, var(--foreground) 8%, transparent)",
      color: "var(--text-primary)",
      display: "inline-flex",
      alignItems: "center",
      justifyContent: "center",
      cursor: "pointer",
      appearance: "none",
      transition: "background-color 120ms ease, transform 100ms ease",
      "&:hover:not(:disabled)": { bgcolor: "color-mix(in srgb, var(--foreground) 15%, transparent)" },
    } as const;
    return (
      <Stack direction="row" spacing={0.85} alignItems="center" sx={{ flexShrink: 0 }} onPointerDown={(e) => e.stopPropagation()}>
        {onMinimize ? (
          <Tooltip title={minimizeLabel}>
            <Box component="button" type="button" aria-label={minimizeLabel} onClick={onMinimize} sx={ubuntuBtnSx}>
              <svg viewBox="0 0 12 12" width="10" height="10"><path d="M2.5 6.5h7" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" /></svg>
            </Box>
          </Tooltip>
        ) : null}
        {onToggleMaximize ? (
          <Tooltip title={maximizeLabel}>
            <Box component="button" type="button" aria-label={maximizeLabel} onClick={onToggleMaximize} sx={ubuntuBtnSx}>
              <svg viewBox="0 0 12 12" width="10" height="10"><rect x="2.6" y="2.6" width="6.8" height="6.8" rx="1" fill="none" stroke="currentColor" strokeWidth="1.4" /></svg>
            </Box>
          </Tooltip>
        ) : null}
        <Tooltip title={closeDisabled ? "" : closeLabel}>
          <Box
            component="button"
            type="button"
            aria-label={closeLabel}
            disabled={closeDisabled}
            onClick={onClose}
            sx={{
              ...ubuntuBtnSx,
              bgcolor: focused ? "#e95420" : "color-mix(in srgb, var(--foreground) 14%, transparent)",
              color: focused ? "#ffffff" : "var(--text-primary)",
              opacity: closeDisabled ? 0.4 : 1,
              "&:hover:not(:disabled)": { bgcolor: "#d84615", color: "#ffffff" },
            }}
          >
            <svg viewBox="0 0 12 12" width="10" height="10"><path d="M3.2 3.2l5.6 5.6M8.8 3.2L3.2 8.8" stroke="currentColor" strokeWidth="1.55" strokeLinecap="round" /></svg>
          </Box>
        </Tooltip>
      </Stack>
    );
  }

  return (
    <Stack
      direction="row"
      spacing={1}
      alignItems="center"
      className="os-traffic-group"
      sx={{
        flexShrink: 0,
        "&:hover .os-traffic-glyph": { opacity: 1 },
      }}
    >
      <TrafficDot label={closeLabel} activeColor="#ff5f57" focused={focused} disabled={closeDisabled} onClick={onClose}>
        <path d="M4.2 4.2L9.8 9.8" />
        <path d="M9.8 4.2L4.2 9.8" />
      </TrafficDot>
      {onMinimize ? (
        <TrafficDot label={minimizeLabel} activeColor="#febc2e" focused={focused} onClick={onMinimize}>
          <path d="M3.8 7H10.2" />
        </TrafficDot>
      ) : null}
      {onToggleMaximize ? (
        <TrafficDot label={maximizeLabel} activeColor="#28c840" focused={focused} onClick={onToggleMaximize}>
          {maximized ? (
            <>
              <path d="M5.4 3.8H3.8V5.4" />
              <path d="M8.6 10.2H10.2V8.6" />
            </>
          ) : (
            <>
              <path d="M4.2 6V4.2H6" />
              <path d="M9.8 8V9.8H8" />
            </>
          )}
        </TrafficDot>
      ) : null}
    </Stack>
  );
}
