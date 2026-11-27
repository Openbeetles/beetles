import Box from "@mui/material/Box";
import Button from "@mui/material/Button";
import MenuItem from "@mui/material/MenuItem";
import Select from "@mui/material/Select";
import Stack from "@mui/material/Stack";
import Switch from "@mui/material/Switch";
import ToggleButton from "@mui/material/ToggleButton";
import ToggleButtonGroup from "@mui/material/ToggleButtonGroup";
import Tooltip from "@mui/material/Tooltip";
import Typography from "@mui/material/Typography";
import RestartAltRounded from "@mui/icons-material/RestartAltRounded";
import { useTranslation } from "react-i18next";
import { FormFieldStack, FormSectionSub, FormSwitchRow } from "../components/form";
import { Os3dIcon } from "../components/Os3dIcon";
import { SettingsSection } from "../components/SettingsSection";
import { OS_ICON_PREFERENCES, OS_ICON_SHELL } from "../config/osIcons";
import { BRAND_COLORS, THEME_BRAND_KEYS, type ThemeBrand } from "../config/themeTokens";
import type { AppLanguage, DockMode, DockPosition, DockSize, ThemeSetting } from "../contexts/appPreferencesContext";
import { useAppPreferences } from "../hooks/useAppPreferences";
import { OsPresetCards } from "./OsPresetCards";

const SEGMENT_GROUP_SX = {
  p: 0.4,
  gap: 0.4,
  borderRadius: "10px",
  bgcolor: "var(--input-idle-well)",
  "& .MuiToggleButtonGroup-grouped": {
    flex: 1,
    minHeight: 32,
    py: 0.4,
    px: 1.25,
    border: "none !important",
    borderRadius: "7.5px !important",
    fontSize: "0.81rem",
    fontWeight: 600,
    textTransform: "none",
    color: "var(--text-secondary)",
    bgcolor: "transparent",
    boxShadow: "none",
    "&.Mui-selected": {
      bgcolor: "var(--card)",
      color: "var(--text-primary)",
      boxShadow: "0 2px 6px rgba(15, 23, 42, 0.1), 0 1px 2px rgba(15, 23, 42, 0.05)",
      "&:hover": { bgcolor: "var(--card)" },
    },
  },
} as const;

export function AppearanceSettingsPanel() {
  const { t } = useTranslation();
  const {
    language,
    setLanguage,
    themeSetting,
    setThemeSetting,
    themeBrand,
    setThemeBrand,
  } = useAppPreferences();

  return (
    <SettingsSection
      pinHeader
      icon={<Os3dIcon src={OS_ICON_PREFERENCES.themeMode} />}
      label={t("settings.themeMode")}
      description={t("settings.subtitle")}
    >
      <FormFieldStack>
        <FormSectionSub title={t("settings.themeMode")}>
          <Stack spacing={2.25}>
            <ToggleButtonGroup
              exclusive
              fullWidth
              value={themeSetting}
              onChange={(_, v: ThemeSetting | null) => v && setThemeSetting(v)}
              sx={SEGMENT_GROUP_SX}
            >
              <ToggleButton value="light">{t("settings.light")}</ToggleButton>
              <ToggleButton value="dark">{t("settings.dark")}</ToggleButton>
              <ToggleButton value="system">{t("settings.system")}</ToggleButton>
            </ToggleButtonGroup>

            <Stack direction="row" alignItems="center" justifyContent="space-between" spacing={2}>
              <Typography sx={{ fontSize: "0.86rem", fontWeight: 600 }}>{t("settings.themeBrand")}</Typography>
              <Stack direction="row" spacing={1.25}>
                {THEME_BRAND_KEYS.map((brand: ThemeBrand) => {
                  const selected = themeBrand === brand;
                  return (
                    <Tooltip key={brand} title={t(`settings.${brand}`)}>
                      <Box
                        component="button"
                        type="button"
                        onClick={() => setThemeBrand(brand)}
                        aria-label={t(`settings.${brand}`)}
                        aria-pressed={selected}
                        sx={{
                          width: 24,
                          height: 24,
                          borderRadius: "50%",
                          border: selected ? "2.5px solid #fff" : "1px solid rgba(255,255,255,0.6)",
                          bgcolor: BRAND_COLORS[brand],
                          cursor: "pointer",
                          boxShadow: selected
                            ? `0 0 0 2px ${BRAND_COLORS[brand]}, 0 4px 10px -2px ${BRAND_COLORS[brand]}`
                            : "0 2px 5px rgba(15, 23, 42, 0.12)",
                          transition: "transform 140ms ease, box-shadow 140ms ease",
                          "&:hover": { transform: "scale(1.1)" },
                        }}
                      />
                    </Tooltip>
                  );
                })}
              </Stack>
            </Stack>

            <OsPresetCards />
          </Stack>
        </FormSectionSub>

        <FormSectionSub title={t("settings.language")}>
          <Select
            size="small"
            fullWidth
            value={language}
            onChange={(e) => setLanguage(e.target.value as AppLanguage)}
            sx={{ maxWidth: 320 }}
          >
            <MenuItem value="zh-CN">{t("settings.langZh")}</MenuItem>
            <MenuItem value="en-US">{t("settings.langEn")}</MenuItem>
          </Select>
        </FormSectionSub>
      </FormFieldStack>
    </SettingsSection>
  );
}

export function DockDesktopSettingsPanel() {
  const { t } = useTranslation();
  const {
    dockPosition,
    setDockPosition,
    dockMode,
    setDockMode,
    dockSize,
    setDockSize,
    dockAutoHide,
    setDockAutoHide,
    dockMagnification,
    setDockMagnification,
    statusBarShowTelemetry,
    setStatusBarShowTelemetry,
    statusBarShowSeconds,
    setStatusBarShowSeconds,
    desktopShowWidgets,
    setDesktopShowWidgets,
    desktopShowSpotlight,
    setDesktopShowSpotlight,
    resetShellPreferences,
  } = useAppPreferences();

  return (
    <SettingsSection
      pinHeader
      icon={<Os3dIcon src={OS_ICON_SHELL.preferences} />}
      label={t("settings.dockSection")}
      description={t("settings.dockAutoHideDesc")}
      accessory={
        <Button size="small" variant="outlined" startIcon={<RestartAltRounded fontSize="small" />} onClick={resetShellPreferences}>
          {t("settings.resetDefaults")}
        </Button>
      }
    >
      <FormFieldStack>
        <FormSectionSub title={t("settings.dockSection")}>
          <Stack spacing={2.25}>
            <Box>
              <Typography sx={{ fontSize: "0.8rem", fontWeight: 600, color: "var(--text-secondary)", mb: 0.75 }}>{t("settings.dockPosition")}</Typography>
              <ToggleButtonGroup exclusive fullWidth value={dockPosition} onChange={(_, v: DockPosition | null) => v && setDockPosition(v)} sx={SEGMENT_GROUP_SX}>
                <ToggleButton value="left">{t("settings.dockPositionLeft")}</ToggleButton>
                <ToggleButton value="bottom">{t("settings.dockPositionBottom")}</ToggleButton>
                <ToggleButton value="right">{t("settings.dockPositionRight")}</ToggleButton>
              </ToggleButtonGroup>
            </Box>
            <Box>
              <Typography sx={{ fontSize: "0.8rem", fontWeight: 600, color: "var(--text-secondary)", mb: 0.75 }}>{t("settings.dockMode")}</Typography>
              <ToggleButtonGroup exclusive fullWidth value={dockMode} onChange={(_, v: DockMode | null) => v && setDockMode(v)} sx={SEGMENT_GROUP_SX}>
                <ToggleButton value="floating">{t("settings.dockModeFloating")}</ToggleButton>
                <ToggleButton value="docked">{t("settings.dockModeDocked")}</ToggleButton>
              </ToggleButtonGroup>
            </Box>
            <Box>
              <Typography sx={{ fontSize: "0.8rem", fontWeight: 600, color: "var(--text-secondary)", mb: 0.75 }}>{t("settings.dockSize")}</Typography>
              <ToggleButtonGroup exclusive fullWidth value={dockSize} onChange={(_, v: DockSize | null) => v && setDockSize(v)} sx={SEGMENT_GROUP_SX}>
                <ToggleButton value="compact">{t("settings.dockSizeCompact")}</ToggleButton>
                <ToggleButton value="standard">{t("settings.dockSizeStandard")}</ToggleButton>
                <ToggleButton value="large">{t("settings.dockSizeLarge")}</ToggleButton>
              </ToggleButtonGroup>
            </Box>
            <FormSwitchRow title={t("settings.dockAutoHide")} description={t("settings.dockAutoHideDesc")} divider={false} control={<Switch checked={dockAutoHide} onChange={(_, v) => setDockAutoHide(v)} />} />
            <FormSwitchRow title={t("settings.dockMagnification")} divider={false} control={<Switch checked={dockMagnification} onChange={(_, v) => setDockMagnification(v)} />} />
          </Stack>
        </FormSectionSub>

        <FormSectionSub title={t("settings.desktopSection")}>
          <Stack spacing={1.75}>
            <FormSwitchRow title={t("settings.desktopShowWidgets")} description={t("settings.desktopShowWidgetsDesc")} divider={false} control={<Switch checked={desktopShowWidgets} onChange={(_, v) => setDesktopShowWidgets(v)} />} />
            <FormSwitchRow title={t("settings.desktopShowSpotlight")} description={t("settings.desktopShowSpotlightDesc")} divider={false} control={<Switch checked={desktopShowSpotlight} onChange={(_, v) => setDesktopShowSpotlight(v)} />} />
          </Stack>
        </FormSectionSub>

        <FormSectionSub title={t("settings.statusBarSection")}>
          <Stack spacing={1.75}>
            <FormSwitchRow title={t("settings.statusBarTelemetry")} description={t("settings.statusBarTelemetryDesc")} divider={false} control={<Switch checked={statusBarShowTelemetry} onChange={(_, v) => setStatusBarShowTelemetry(v)} />} />
            <FormSwitchRow title={t("settings.statusBarSeconds")} divider={false} control={<Switch checked={statusBarShowSeconds} onChange={(_, v) => setStatusBarShowSeconds(v)} />} />
          </Stack>
        </FormSectionSub>
      </FormFieldStack>
    </SettingsSection>
  );
}
