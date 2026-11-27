import type { ReactNode } from "react";
import Box from "@mui/material/Box";
import Dialog from "@mui/material/Dialog";
import Stack from "@mui/material/Stack";
import Typography from "@mui/material/Typography";
import type { SxProps, Theme } from "@mui/material/styles";
import { OsTrafficLights } from "../desktop/OsTrafficLights";
import { useAppPreferences } from "../hooks/useAppPreferences";

export interface OsWindowDialogProps {
  open: boolean;
  titleId?: string;
  title: string;
  subtitle?: string;
  icon?: ReactNode;
  closeLabel?: string;
  closeDisabled?: boolean;
  onClose: () => void;
  onModalClose?: (reason: "backdropClick" | "escapeKeyDown") => void;
  disableEscapeKeyDown?: boolean;
  onMinimize?: () => void;
  minimizeLabel?: string;
  fullScreen?: boolean;
  onToggleFullScreen?: () => void;
  fullScreenLabel?: string;
  headerRight?: ReactNode;
  footer?: ReactNode;
  maxWidth?: "xs" | "sm" | "md" | "lg" | "xl" | false;
  fullWidth?: boolean;
  paperSx?: SxProps<Theme>;
  bodySx?: SxProps<Theme>;
  children: ReactNode;
}

export function OsWindowDialog({
  open,
  titleId,
  title,
  subtitle,
  icon,
  closeLabel = "Close",
  closeDisabled = false,
  onClose,
  onModalClose,
  disableEscapeKeyDown = false,
  onMinimize,
  minimizeLabel = "Minimize",
  fullScreen = false,
  onToggleFullScreen,
  fullScreenLabel = "Full Screen",
  headerRight,
  footer,
  maxWidth = "md",
  fullWidth = true,
  paperSx,
  bodySx,
  children,
}: OsWindowDialogProps) {
  const { osPreset } = useAppPreferences();
  const isRightCaption = osPreset === "windows" || osPreset === "ubuntu";
  const handleDialogClose = (_: object, reason: "backdropClick" | "escapeKeyDown") => {
    if (closeDisabled) return;
    if (onModalClose) {
      onModalClose(reason);
      return;
    }
    onClose();
  };

  return (
    <Dialog
      open={open}
      onClose={handleDialogClose}
      disableEscapeKeyDown={disableEscapeKeyDown || closeDisabled}
      maxWidth={maxWidth}
      fullWidth={fullWidth}
      fullScreen={fullScreen}
      aria-labelledby={titleId}
      slotProps={{
        backdrop: {
          sx: {
            backgroundColor: "var(--backdrop-overlay)",
            backdropFilter: "blur(6px)",
            WebkitBackdropFilter: "blur(6px)",
          },
        },
        paper: {
          className: open ? `os-dialog-pop-${osPreset}` : undefined,
          sx: [
            {
              display: "flex",
              flexDirection: "column",
              overflow: "hidden",
              borderRadius: fullScreen ? 0 : "var(--radius-card)",
              border: fullScreen ? "none" : "1px solid var(--card-glass-border)",
              backgroundColor: "var(--dialog-glass)",
              backdropFilter: "blur(var(--glass-blur)) saturate(160%)",
              WebkitBackdropFilter: "blur(var(--glass-blur)) saturate(160%)",
              boxShadow: fullScreen ? "none" : "var(--card-glass-shadow)",
              backgroundImage: "none",
            },
            ...(Array.isArray(paperSx) ? paperSx : paperSx ? [paperSx] : []),
          ],
        },
      }}
    >
      <Box
        sx={{
          minHeight: 48,
          px: 2,
          py: 1,
          flexShrink: 0,
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 1.5,
          borderBottom: "1px solid color-mix(in srgb, var(--border) 55%, transparent)",
          bgcolor: "color-mix(in srgb, var(--surface) 42%, transparent)",
          "&:hover .os-window-dot-glyph": { opacity: 1 },
        }}
      >
        <Stack direction="row" spacing={1.25} alignItems="center" sx={{ minWidth: 0, flex: 1 }}>
          {!isRightCaption ? (
            <OsTrafficLights
              focused
              maximized={fullScreen}
              closeLabel={closeLabel}
              minimizeLabel={minimizeLabel}
              maximizeLabel={fullScreenLabel}
              closeDisabled={closeDisabled}
              onClose={onClose}
              onMinimize={onMinimize}
              onToggleMaximize={onToggleFullScreen}
            />
          ) : null}
          {icon ? <Box sx={{ display: "inline-flex", flexShrink: 0 }}>{icon}</Box> : null}
          <Box sx={{ minWidth: 0, display: "flex", alignItems: "baseline", gap: 1 }}>
            <Typography
              id={titleId}
              component="h2"
              noWrap
              sx={{ fontSize: "0.9rem", fontWeight: 700, color: "var(--text-primary)", lineHeight: 1.3 }}
            >
              {title}
            </Typography>
            {subtitle ? (
              <Typography
                noWrap
                title={subtitle}
                sx={{ fontSize: "0.78rem", color: "var(--text-tertiary)", minWidth: 0 }}
              >
                {subtitle}
              </Typography>
            ) : null}
          </Box>
        </Stack>
        <Stack direction="row" spacing={1} alignItems="center" sx={{ flexShrink: 0 }}>
          {headerRight ? <Box sx={{ flexShrink: 0 }}>{headerRight}</Box> : null}
          {isRightCaption ? (
            <OsTrafficLights
              focused
              maximized={fullScreen}
              closeLabel={closeLabel}
              minimizeLabel={minimizeLabel}
              maximizeLabel={fullScreenLabel}
              closeDisabled={closeDisabled}
              onClose={onClose}
              onMinimize={onMinimize}
              onToggleMaximize={onToggleFullScreen}
            />
          ) : null}
        </Stack>
      </Box>
      <Box sx={[{ flex: "1 1 auto", minHeight: 0, display: "flex", flexDirection: "column", overflow: "hidden" }, ...(Array.isArray(bodySx) ? bodySx : bodySx ? [bodySx] : [])]}>
        {children}
      </Box>
      {footer ? <Box sx={{ flexShrink: 0 }}>{footer}</Box> : null}
    </Dialog>
  );
}
