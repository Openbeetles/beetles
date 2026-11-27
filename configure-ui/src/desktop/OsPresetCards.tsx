import type { ReactNode } from "react";
import Box from "@mui/material/Box";
import Typography from "@mui/material/Typography";
import CheckCircleRoundedIcon from "@mui/icons-material/CheckCircleRounded";
import { useTranslation } from "react-i18next";
import { BeetleIcon } from "../components/BeetleIcon";
import type { OsDesktopPreset } from "../contexts/appPreferencesContext";
import { useAppPreferences } from "../hooks/useAppPreferences";

const TILE_SHELL_SX = {
  width: 54,
  height: 54,
  borderRadius: "15px",
  display: "grid",
  placeItems: "center",
  position: "relative",
  overflow: "hidden",
  boxShadow: [
    "0 10px 18px -6px rgba(15, 23, 42, 0.22)",
    "0 2px 5px rgba(15, 23, 42, 0.10)",
    "inset 0 1.5px 1px rgba(255, 255, 255, 0.72)",
    "inset 0 -2px 3px rgba(15, 23, 42, 0.18)",
  ].join(", "),
} as const;

function BeetleSkeuoTile() {
  return (
    <Box
      sx={{
        ...TILE_SHELL_SX,
        background: "linear-gradient(145deg, #f5f3ff 0%, #ddd6fe 52%, #c4b5fd 100%)",
      }}
    >
      <BeetleIcon motion="idle" sx={{ width: 34, height: 34 }} />
    </Box>
  );
}

function WindowsSkeuoTile() {
  return (
    <Box
      sx={{
        ...TILE_SHELL_SX,
        background: "linear-gradient(145deg, #e0f2fe 0%, #bae6fd 52%, #7dd3fc 100%)",
      }}
    >
      <svg viewBox="0 0 36 36" width="30" height="30" aria-hidden="true">
        <defs>
          <linearGradient id="winPaneTl" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stopColor="#38bdf8" />
            <stop offset="100%" stopColor="#0284c7" />
          </linearGradient>
          <linearGradient id="winPaneBr" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stopColor="#0ea5e9" />
            <stop offset="100%" stopColor="#1d4ed8" />
          </linearGradient>
        </defs>
        <rect x="4" y="4" width="12.8" height="12.8" rx="2.6" fill="url(#winPaneTl)" />
        <rect x="19.2" y="4" width="12.8" height="12.8" rx="2.6" fill="#0284c7" />
        <rect x="4" y="19.2" width="12.8" height="12.8" rx="2.6" fill="#0284c7" />
        <rect x="19.2" y="19.2" width="12.8" height="12.8" rx="2.6" fill="url(#winPaneBr)" />
      </svg>
    </Box>
  );
}

function MacOsSkeuoTile() {
  return (
    <Box
      sx={{
        ...TILE_SHELL_SX,
        background: "linear-gradient(135deg, #3b82f6 0%, #2563eb 49%, #dbeafe 50%, #eff6ff 100%)",
      }}
    >
      <svg viewBox="0 0 36 36" width="32" height="32" aria-hidden="true">
        <path
          d="M19.5 6.5C17.8 11.8 16.8 16.2 16.6 20.5H20.2C20 23.2 19.6 26.2 18.9 29.5"
          fill="none"
          stroke="#1e3a8a"
          strokeWidth="2.1"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
        <circle cx="11.5" cy="14" r="1.7" fill="#ffffff" />
        <circle cx="24.5" cy="14" r="1.7" fill="#1e3a8a" />
        <path
          d="M10.5 22.2C13.2 25.4 22.8 25.4 25.5 22.2"
          fill="none"
          stroke="#1e3a8a"
          strokeWidth="2.2"
          strokeLinecap="round"
        />
      </svg>
    </Box>
  );
}

function UbuntuSkeuoTile() {
  return (
    <Box
      sx={{
        ...TILE_SHELL_SX,
        background: "linear-gradient(145deg, #fb923c 0%, #ea580c 55%, #9a3412 100%)",
      }}
    >
      <svg viewBox="0 0 36 36" width="31" height="31" aria-hidden="true">
        <circle cx="18" cy="18" r="8.2" fill="none" stroke="#ffffff" strokeWidth="2.8" strokeDasharray="13.5 3.7" />
        <circle cx="8.2" cy="18" r="2.7" fill="#ffffff" />
        <circle cx="22.9" cy="9.5" r="2.7" fill="#ffffff" />
        <circle cx="22.9" cy="26.5" r="2.7" fill="#ffffff" />
      </svg>
    </Box>
  );
}

export function OsPresetCards() {
  const { t } = useTranslation();
  const { osPreset, applyOsPreset } = useAppPreferences();

  const items: Array<{ id: OsDesktopPreset; label: string; icon: ReactNode }> = [
    { id: "beetle", label: t("settings.osPresetBeetle"), icon: <BeetleSkeuoTile /> },
    { id: "windows", label: t("settings.osPresetWindows"), icon: <WindowsSkeuoTile /> },
    { id: "macos", label: t("settings.osPresetMacos"), icon: <MacOsSkeuoTile /> },
    { id: "ubuntu", label: t("settings.osPresetUbuntu"), icon: <UbuntuSkeuoTile /> },
  ];

  return (
    <Box>
      <Typography sx={{ fontSize: "0.86rem", fontWeight: 600, mb: 1.25 }}>
        {t("settings.osPresetTitle")}
      </Typography>
      <Box
        sx={{
          display: "grid",
          gridTemplateColumns: { xs: "repeat(2, minmax(0, 1fr))", sm: "repeat(4, minmax(0, 1fr))" },
          gap: 1.25,
        }}
      >
        {items.map((item) => {
          const selected = osPreset === item.id;
          return (
            <Box
              key={item.id}
              component="button"
              type="button"
              onClick={() => applyOsPreset(item.id)}
              aria-pressed={selected}
              sx={{
                position: "relative",
                display: "flex",
                flexDirection: "column",
                alignItems: "center",
                justifyContent: "center",
                gap: 1.1,
                py: 1.75,
                px: 1,
                borderRadius: "16px",
                border: selected
                  ? "1.5px solid var(--primary)"
                  : "1px solid var(--card-glass-border)",
                bgcolor: selected
                  ? "color-mix(in srgb, var(--primary) 8%, var(--card))"
                  : "var(--window-group-surface)",
                boxShadow: selected
                  ? "0 8px 20px -8px color-mix(in srgb, var(--primary) 35%, transparent)"
                  : "none",
                cursor: "pointer",
                font: "inherit",
                color: "inherit",
                transition: "transform 160ms ease, background-color 160ms ease, border-color 160ms ease",
                "&:hover": {
                  transform: "translateY(-2px)",
                  bgcolor: selected
                    ? "color-mix(in srgb, var(--primary) 10%, var(--card))"
                    : "var(--card)",
                },
              }}
            >
              {selected ? (
                <CheckCircleRoundedIcon
                  sx={{
                    position: "absolute",
                    top: 7,
                    right: 7,
                    fontSize: 16,
                    color: "var(--primary)",
                  }}
                />
              ) : null}
              {item.icon}
              <Typography
                sx={{
                  fontSize: "0.82rem",
                  fontWeight: selected ? 700 : 600,
                  color: selected ? "var(--primary)" : "var(--text-primary)",
                }}
              >
                {item.label}
              </Typography>
            </Box>
          );
        })}
      </Box>
    </Box>
  );
}
