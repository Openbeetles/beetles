import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import Box from "@mui/material/Box";
import Chip from "@mui/material/Chip";
import InputAdornment from "@mui/material/InputAdornment";
import Stack from "@mui/material/Stack";
import TextField from "@mui/material/TextField";
import ToggleButton from "@mui/material/ToggleButton";
import ToggleButtonGroup from "@mui/material/ToggleButtonGroup";
import Typography from "@mui/material/Typography";
import SearchRounded from "@mui/icons-material/SearchRounded";
import {
  InlineAlert,
  PageLoadErrorState,
  PanelStateBlock,
  PanelStateLoading,
  SectionLoadingSkeleton,
  splitPageErrorState,
} from "../components/form";
import { Os3dIcon } from "../components/Os3dIcon";
import { SettingsSection } from "../components/SettingsSection";
import { OS_ICON_NAV } from "../config/osIcons";
import { ToolGlyph } from "./toolIcons";
import type { ToolInfo } from "../api/endpoints/tools";
import { useDeviceApi } from "../hooks/useDeviceApi";
import { createAsyncState } from "../types/asyncState";
import {
  apiResultIndicatesUnsupportedEndpoint,
  endpointSupportedByInventory,
  parseRootInventory,
} from "../api/rootInventory";
import { SETTINGS_LIST_ROW_PLATE_SX } from "../theme/listItemStyles";
import { PAGE_STACK_OUTER_SX } from "../theme/panelStyles";
import { translateApiError } from "../i18n/apiErrors";

type ToolCategory = "all" | "system" | "web" | "hardware" | "office" | "media";

function classifyTool(name: string): Exclude<ToolCategory, "all"> {
  if (/^(web_|http_|network|proxy_)/.test(name)) return "web";
  if (/^(board_|device_|i2c_|sensor_|lua_)/.test(name)) return "hardware";
  if (/^(calendar|mail|documents|document_|pdf_|contacts_|office_)/.test(name)) return "office";
  if (/^(voice_|analyze_image)/.test(name)) return "media";
  return "system";
}

export function ToolsPage() {
  const { t } = useTranslation();
  const { api, ready, deviceConnected, connectionChecking } = useDeviceApi();
  const [state, setState] = useState(createAsyncState<ToolInfo[]>([]));
  const [unsupportedEndpoint, setUnsupportedEndpoint] = useState(false);
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState<ToolCategory>("all");

  const load = useCallback(async () => {
    if (!ready || !deviceConnected) return;
    setState((prev) => ({ ...prev, loading: true, error: "" }));
    setUnsupportedEndpoint(false);
    const res = await api.tools.list();
    if (res.ok && res.data) {
      setUnsupportedEndpoint(false);
      setState({ loading: false, error: "", data: res.data });
    } else {
      let nextError = res.error ?? "";
      let nextUnsupported = false;
      if (apiResultIndicatesUnsupportedEndpoint(res) || res.errorKey === "common.not_found" || res.status === 404) {
        const probe = await api.device.probe();
        const inventory = probe.ok ? parseRootInventory(probe.data) : null;
        if (apiResultIndicatesUnsupportedEndpoint(res) || !endpointSupportedByInventory(inventory, "GET /api/tools")) {
          nextUnsupported = true;
          nextError = "";
        }
      }
      setUnsupportedEndpoint(nextUnsupported);
      setState((prev) => ({
        ...prev,
        loading: false,
        error: nextUnsupported ? "" : translateApiError(t, nextError, "common.error"),
      }));
    }
  }, [api.device, api.tools, deviceConnected, ready, t]);

  useEffect(() => {
    if (!ready || !deviceConnected) {
      queueMicrotask(() => {
        setUnsupportedEndpoint(false);
        setState(createAsyncState<ToolInfo[]>([]));
      });
      return;
    }
    const id = window.setTimeout(() => void load(), 0);
    return () => window.clearTimeout(id);
  }, [deviceConnected, ready, load]);

  const filteredTools = useMemo(() => {
    const q = query.trim().toLowerCase();
    return state.data.filter((tool) => {
      const cat = classifyTool(tool.name);
      if (category !== "all" && cat !== category) return false;
      if (!q) return true;
      const label = t(tool.i18n_key, { defaultValue: tool.name }).toLowerCase();
      return tool.name.toLowerCase().includes(q) || label.includes(q);
    });
  }, [category, query, state.data, t]);

  const showConnectionLoading = ready && connectionChecking && !deviceConnected;
  const showConnectState = !showConnectionLoading && (!ready || !deviceConnected);
  const listErrorState = splitPageErrorState({
    hasData: state.data.length > 0,
    loading: state.loading,
    error: state.error,
    suppress: showConnectState || showConnectionLoading || unsupportedEndpoint,
  });

  const catLabelKey: Record<ToolCategory, string> = {
    all: "tools.catAll",
    system: "tools.catSystem",
    web: "tools.catWeb",
    hardware: "tools.catHardware",
    office: "tools.catOffice",
    media: "tools.catMedia",
  };

  return (
    <Box sx={PAGE_STACK_OUTER_SX}>
      <InlineAlert message={listErrorState.inlineError} onRetry={load} />
      <SettingsSection
        pinHeader
        surfaceTone={state.loading ? "loading" : "default"}
        sx={{ flex: 1, minHeight: 0 }}
        icon={<Os3dIcon src={OS_ICON_NAV["/tools"]} />}
        label={t("tools.sectionMain")}
        description={t("tools.sectionMainDesc")}
        belowTitleRow={
          !state.loading && state.data.length > 0 ? (
            <Chip size="small" variant="outlined" label={t("tools.summaryCount", { count: state.data.length })} sx={{ height: 22, fontSize: "var(--font-size-caption)", color: "var(--text-tertiary)" }} />
          ) : null
        }
      >
        {showConnectionLoading || state.loading ? (
          <PanelStateLoading><SectionLoadingSkeleton /></PanelStateLoading>
        ) : showConnectState ? (
          <PanelStateBlock tone="neutral" icon={<Os3dIcon src={OS_ICON_NAV["/tools"]} variant="inline" />} title={ready ? t("device.connectFirst") : t("device.bannerNeedDevice")} description={t("tools.connectDesc")} />
        ) : unsupportedEndpoint ? (
          <PanelStateBlock tone="neutral" icon={<Os3dIcon src={OS_ICON_NAV["/tools"]} variant="inline" />} title={t("tools.unsupportedTitle")} description={t("tools.unsupportedDesc")} />
        ) : listErrorState.blockingError ? (
          <PageLoadErrorState message={listErrorState.blockingError} onRetry={load} />
        ) : state.data.length === 0 ? (
          <PanelStateBlock tone="neutral" icon={<Os3dIcon src={OS_ICON_NAV["/tools"]} />} title={t("tools.emptyList")} />
        ) : (
          <Stack spacing={2}>
            <Stack direction={{ xs: "column", md: "row" }} spacing={1.5} alignItems={{ xs: "stretch", md: "center" }} justifyContent="space-between" sx={{ minWidth: 0 }}>
              <Box sx={{ minWidth: 0, flex: 1, display: "flex" }}>
                <ToggleButtonGroup
                  exclusive
                  size="small"
                  value={category}
                  onChange={(_, v: ToolCategory | null) => v && setCategory(v)}
                  onWheel={(e) => {
                    if (e.deltaY !== 0 && e.currentTarget.scrollWidth > e.currentTarget.clientWidth) {
                      e.currentTarget.scrollLeft += e.deltaY;
                    }
                  }}
                >
                  {(Object.keys(catLabelKey) as ToolCategory[]).map((key) => (
                    <ToggleButton key={key} value={key} sx={{ px: 1.5, minHeight: 28, fontSize: "0.78rem", fontWeight: 600 }}>
                      {t(catLabelKey[key])}
                    </ToggleButton>
                  ))}
                </ToggleButtonGroup>
              </Box>
              <TextField
                hiddenLabel
                size="small"
                placeholder={t("tools.searchPlaceholder")}
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                sx={{ width: { xs: "100%", md: 224 }, flexShrink: 0 }}
                slotProps={{
                  input: {
                    startAdornment: (
                      <InputAdornment position="start">
                        <SearchRounded fontSize="small" sx={{ color: "var(--text-tertiary)" }} />
                      </InputAdornment>
                    ),
                  },
                }}
              />
            </Stack>
            <Box sx={{ display: "grid", gap: 1.25, gridTemplateColumns: { xs: "1fr", sm: "repeat(2, minmax(0, 1fr))", lg: "repeat(3, minmax(0, 1fr))" } }}>
              {filteredTools.map((tool) => {
                const cat = classifyTool(tool.name);
                const label = t(tool.i18n_key, { defaultValue: tool.name });
                return (
                  <Box key={tool.name} sx={{ ...SETTINGS_LIST_ROW_PLATE_SX, p: 1.5, display: "flex", alignItems: "center", gap: 1.4, minWidth: 0 }}>
                    <Box sx={{ width: 38, height: 38, borderRadius: "var(--radius-control)", bgcolor: "color-mix(in srgb, var(--primary) 8%, var(--surface))", display: "grid", placeItems: "center", flexShrink: 0 }}>
                      <ToolGlyph name={tool.name} />
                    </Box>
                    <Box sx={{ minWidth: 0, flex: 1 }}>
                      <Typography noWrap title={label} sx={{ fontSize: "var(--font-size-body-sm)", fontWeight: 600, color: "var(--text-primary)" }}>
                        {label}
                      </Typography>
                      <Stack direction="row" spacing={0.75} alignItems="center" sx={{ mt: 0.35, minWidth: 0 }}>
                        <Typography sx={{ fontSize: "0.68rem", fontWeight: 600, px: 0.65, py: 0.15, borderRadius: "var(--radius-full)", bgcolor: "color-mix(in srgb, var(--foreground) 5%, transparent)", color: "var(--text-secondary)", flexShrink: 0 }}>
                          {t(catLabelKey[cat])}
                        </Typography>
                        <Typography noWrap title={tool.name} sx={{ fontFamily: "var(--font-mono)", fontSize: "0.74rem", color: "var(--text-tertiary)" }}>
                          {tool.name}
                        </Typography>
                      </Stack>
                    </Box>
                  </Box>
                );
              })}
            </Box>
          </Stack>
        )}
      </SettingsSection>
    </Box>
  );
}
