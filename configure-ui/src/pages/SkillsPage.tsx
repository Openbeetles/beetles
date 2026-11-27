import {
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import Box from "@mui/material/Box";
import CircularProgress from "@mui/material/CircularProgress";
import Button from "@mui/material/Button";
import Chip from "@mui/material/Chip";
import IconButton from "@mui/material/IconButton";
import List from "@mui/material/List";
import ListItem from "@mui/material/ListItem";
import Stack from "@mui/material/Stack";
import Switch from "@mui/material/Switch";
import Typography from "@mui/material/Typography";
import VisibilityOutlined from "@mui/icons-material/VisibilityOutlined";
import { ChatMarkdownMessage } from "../components/ChatMarkdownMessage";
import { OsWindowDialog } from "../components/OsWindowDialog";
import {
  InlineAlert,
  PanelStateBlock,
  PageLoadErrorState,
  PanelStateLoading,
  SectionLoadingSkeleton,
  splitPageErrorState,
} from "../components/form";
import { Os3dIcon } from "../components/Os3dIcon";
import { SkillMonogramBadge } from "../components/SkillMonogramBadge";
import { SettingsSection } from "../components/SettingsSection";
import { OS_ICON_NAV } from "../config/osIcons";
import { useDeviceApi, type SkillItem } from "../hooks/useDeviceApi";
import { useToast } from "../hooks/useToast";
import {
  DIALOG_FOOTER_GUTTER_WIDE_SX,
  PAGE_STACK_OUTER_SX,
  TEXT_COLOR,
  TEXT_SUBSECTION_TITLE_SX,
} from "../theme/panelStyles";
import { LAYOUT_TOKENS } from "../config/themeTokens";
import { createAsyncState } from "../types/asyncState";
import {
  apiResultIndicatesUnsupportedEndpoint,
  endpointSupportedByInventory,
  parseRootInventory,
} from "../api/rootInventory";
import { SETTINGS_LIST_ROW_PLATE_SX } from "../theme/listItemStyles";
import { createTintedChipSx } from "../theme/chipStyles";
import { translateApiError } from "../i18n/apiErrors";
import { createLatestRequestGuard } from "../util/latestRequest";

const SKILL_UPPERCASE_TOKENS = new Set([
  "ai",
  "api",
  "cli",
  "cpu",
  "dns",
  "gpu",
  "http",
  "https",
  "json",
  "llm",
  "mdx",
  "os",
  "pdf",
  "ssh",
  "sql",
  "sse",
  "tcp",
  "tts",
  "udp",
  "ui",
  "url",
  "yaml",
  "xml",
]);

function formatSkillToken(token: string): string {
  if (!token) return token;
  const lower = token.toLowerCase();
  if (SKILL_UPPERCASE_TOKENS.has(lower)) return lower.toUpperCase();
  return lower.charAt(0).toUpperCase() + lower.slice(1);
}

function humanizeSkillName(name: string): string {
  const tokens = name.split(/[_-]+/).filter(Boolean);
  if (tokens.length === 0) return name;
  return tokens.map(formatSkillToken).join(" ");
}

/** 标题行下方统计：弱对比，避免抢 SettingsSection 主标题 */
const SKILLS_SUMMARY_CHIP_SX = {
  height: 22,
  fontSize: "var(--font-size-caption)",
  fontWeight: 500,
  color: "var(--text-tertiary)",
  borderColor: "color-mix(in srgb, var(--border) 88%, transparent)",
  bgcolor: "transparent",
  backgroundImage: "none",
  boxShadow: "none",
  "& .MuiChip-label": { px: 1, py: 0 },
} as const;

const SKILLS_SUMMARY_ENABLED_CHIP_SX = {
  ...SKILLS_SUMMARY_CHIP_SX,
  ...createTintedChipSx("var(--primary)", {
    height: 22,
    bgStrength: 4,
    borderStrength: 16,
    fontSize: "var(--font-size-caption)",
    fontWeight: 600,
  }),
  boxShadow: "none",
} as const;

export function SkillsPage() {
  const { t } = useTranslation();
  const { showToast } = useToast();
  const { api, ready, canAccessProtectedApis } = useDeviceApi();
  const [listState, setListState] = useState(
    createAsyncState<{ skills: SkillItem[]; order: string[] }>({
      skills: [],
      order: [],
    }),
  );
  const [unsupportedEndpoint, setUnsupportedEndpoint] = useState(false);
  const [contentName, setContentName] = useState<string | null>(null);
  const [skillContent, setSkillContent] = useState("");
  const [contentLoading, setContentLoading] = useState(false);
  const contentLoadGuardRef = useRef(createLatestRequestGuard());

  const loadList = useCallback(async (openOperatorWindow = false) => {
    if (!ready) return;
    setListState((prev) => ({ ...prev, loading: true, error: "" }));
    setUnsupportedEndpoint(false);
    const res = await api.skills.list({
      operatorWindowPolicy: openOperatorWindow ? "auto" : "manual",
    });
    if (res.ok && res.data) {
      setUnsupportedEndpoint(false);
      setListState({
        loading: false,
        error: "",
        data: { skills: res.data.skills, order: res.data.order ?? [] },
      });
    } else {
      let nextError = res.error ?? "";
      let nextUnsupported = false;
      if (
        apiResultIndicatesUnsupportedEndpoint(res) ||
        res.errorKey === "common.not_found" ||
        res.status === 404
      ) {
        const probe = await api.device.probe();
        const inventory = probe.ok ? parseRootInventory(probe.data) : null;
        if (
          apiResultIndicatesUnsupportedEndpoint(res) ||
          !endpointSupportedByInventory(inventory, "GET /api/skills")
        ) {
          nextUnsupported = true;
          nextError = "";
        }
      }
      setUnsupportedEndpoint(nextUnsupported);
      setListState((prev) => ({
        ...prev,
        loading: false,
        error: nextUnsupported ? "" : nextError,
      }));
    }
  }, [api.device, api.skills, ready]);

  useEffect(() => {
    if (!ready) {
      queueMicrotask(() => {
        setUnsupportedEndpoint(false);
        setListState(
          createAsyncState<{ skills: SkillItem[]; order: string[] }>({
            skills: [],
            order: [],
          }),
        );
      });
      return;
    }
    const id = window.setTimeout(() => {
      void loadList();
    }, 0);
    return () => window.clearTimeout(id);
  }, [ready, loadList]);

  useEffect(() => {
    const guard = contentLoadGuardRef.current;
    return () => guard.invalidate();
  }, []);

  const handleToggleEnabled = async (name: string, enabled: boolean) => {
    const res = await api.skills.post({ name, enabled });
    if (res.ok)
      setListState((prev) => ({
        ...prev,
        data: {
          ...prev.data,
          skills: prev.data.skills.map((s) =>
            s.name === name ? { ...s, enabled } : s,
          ),
        },
      }));
    else showToast(translateApiError(t, res.error, "common.error"), { variant: "error" });
  };

  const openContent = async (name: string) => {
    const requestId = contentLoadGuardRef.current.next();
    setContentName(name);
    setSkillContent("");
    setContentLoading(true);
    const res = await api.skills.getContent(name);
    if (!contentLoadGuardRef.current.isCurrent(requestId)) return;
    setContentLoading(false);
    if (res.ok) {
      const content = res.data ?? "";
      setSkillContent(content);
    } else {
      showToast(translateApiError(t, res.error, "common.error"), { variant: "error" });
      setContentName(null);
    }
  };

  const closeContent = () => {
    contentLoadGuardRef.current.invalidate();
    setContentName(null);
  };

  const skills = listState.data.skills;
  const order = listState.data.order;
  const displayOrder = order.length ? order : skills.map((s) => s.name);
  const orderedSkills = displayOrder
    .map((name) => skills.find((s) => s.name === name))
    .filter((s): s is SkillItem => !!s);
  const missingFromOrder = skills.filter((s) => !displayOrder.includes(s.name));
  const listToShow = [...orderedSkills, ...missingFromOrder];
  const enabledCount = listToShow.filter((skill) => skill.enabled).length;
  const listErrorState = splitPageErrorState({
    hasData: listToShow.length > 0,
    loading: listState.loading,
    error: listState.error,
    suppress: unsupportedEndpoint,
  });

  return (
    <Box sx={PAGE_STACK_OUTER_SX}>
      <InlineAlert message={listErrorState.inlineError} onRetry={() => loadList(true)} />
      <SettingsSection
        pinHeader
        surfaceTone={listState.loading ? "loading" : "default"}
        sx={{ flex: 1, minHeight: 0 }}
        icon={<Os3dIcon src={OS_ICON_NAV["/skills"]} />}
        label={t("skills.sectionList")}
        description={t("skills.sectionListDesc")}
        belowTitleRow={
          !listState.loading && listToShow.length > 0 ? (
            <Stack
              direction="row"
              spacing={0.75}
              useFlexGap
              flexWrap="wrap"
              sx={{ opacity: 0.92 }}
            >
              <Chip
                size="small"
                variant="outlined"
                label={t("skills.summaryTotal", { count: listToShow.length })}
                sx={SKILLS_SUMMARY_CHIP_SX}
              />
              <Chip
                size="small"
                variant="outlined"
                label={t("skills.summaryEnabled", { count: enabledCount })}
                sx={SKILLS_SUMMARY_ENABLED_CHIP_SX}
              />
            </Stack>
          ) : null
        }

      >
        {listState.loading ? (
          <PanelStateLoading>
            <SectionLoadingSkeleton />
          </PanelStateLoading>
        ) : unsupportedEndpoint ? (
          <PanelStateBlock
            tone="neutral"
            icon={<Os3dIcon src={OS_ICON_NAV["/skills"]} variant="inline" />}
            title={t("skills.unsupportedTitle")}
            description={t("skills.unsupportedDesc")}
          />
        ) : listErrorState.blockingError ? (
          <PageLoadErrorState
            message={listErrorState.blockingError}
            onRetry={() => loadList(true)}
          />
        ) : listToShow.length === 0 ? (
          <PanelStateBlock
            tone="neutral"
            icon={<Os3dIcon src={OS_ICON_NAV["/skills"]} />}
            title={t("skills.emptyList")}
          />
        ) : (
          <List
            disablePadding
            sx={{
              display: "grid",
              gap: LAYOUT_TOKENS.spacingInlineTight,
              width: "100%",
              pr: 0.5,
              alignContent: "start",
              gridTemplateColumns: {
                xs: "minmax(0, 1fr)",
                xl: "repeat(2, minmax(0, 1fr))",
              },
            }}
          >
            {listToShow.map((skill) => (
              <ListItem key={skill.name} disablePadding sx={{ display: "block" }}>
                <Box
                  sx={{
                    ...SETTINGS_LIST_ROW_PLATE_SX,
                    px: { xs: 1.75, sm: 2 },
                    py: 1.25,
                    display: "grid",
                    gridTemplateColumns: {
                      xs: "minmax(0, 1fr)",
                      sm: "minmax(0, 1fr) auto",
                    },
                    columnGap: 1.5,
                    rowGap: 0.75,
                    alignItems: "center",
                  }}
                >
                  <Box
                    sx={{
                      display: "flex",
                      alignItems: "center",
                      gap: 1.5,
                      minWidth: 0,
                    }}
                  >
                    <SkillMonogramBadge name={skill.name} />
                    <Box
                      sx={{
                        minWidth: 0,
                        display: "grid",
                        gap: 0.5,
                        alignContent: "center",
                      }}
                    >
                      <Box
                        sx={{
                          minWidth: 0,
                        }}
                      >
                        <Typography
                          title={humanizeSkillName(skill.name)}
                          sx={{
                            ...TEXT_SUBSECTION_TITLE_SX,
                            minWidth: 0,
                            color: "var(--text-primary)",
                            fontSize: "var(--font-size-body-sm)",
                            fontWeight: 600,
                            lineHeight: 1.35,
                            whiteSpace: "nowrap",
                            overflow: "hidden",
                            textOverflow: "ellipsis",
                          }}
                        >
                          {humanizeSkillName(skill.name)}
                        </Typography>
                      </Box>
                      <Box
                        sx={{
                          display: "flex",
                          alignItems: "center",
                          gap: 0.625,
                          minWidth: 0,
                        }}
                      >
                        <Box
                          component="span"
                          sx={{
                            flexShrink: 0,
                            px: 0.6,
                            py: 0.22,
                            borderRadius: 999,
                            fontSize: "0.7rem",
                            fontWeight: 600,
                            letterSpacing: "0.02em",
                            lineHeight: 1,
                            color: "var(--text-secondary)",
                            border: "1px solid var(--border)",
                          }}
                        >
                          {t("skills.kindBuiltin")}
                        </Box>
                        <Typography
                          title={skill.name}
                          sx={{
                            minWidth: 0,
                            flex: "1 1 auto",
                            fontFamily: "var(--font-mono)",
                            fontSize: "0.76rem",
                            lineHeight: 1.35,
                            color: "var(--text-tertiary)",
                            whiteSpace: "nowrap",
                            overflow: "hidden",
                            textOverflow: "ellipsis",
                          }}
                        >
                          {skill.name}
                        </Typography>
                      </Box>
                    </Box>
                  </Box>

                  <Box
                    sx={{
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "flex-end",
                      gap: 0.625,
                      flexShrink: 0,
                      minWidth: 108,
                      gridColumn: { xs: "1 / -1", sm: "auto" },
                      justifySelf: "end",
                    }}
                  >
                    <Box
                      sx={{
                        display: "flex",
                        alignItems: "center",
                        gap: 0.125,
                        px: 0.3,
                        py: 0.25,
                        borderRadius: "calc(var(--radius-control) + 2px)",
                        border:
                          "1px solid color-mix(in srgb, #fff 42%, var(--border))",
                        backgroundColor:
                          "color-mix(in srgb, var(--surface) 84%, var(--card))",
                        backgroundImage:
                          "linear-gradient(180deg, color-mix(in srgb, #fff 12%, transparent) 0%, transparent 100%)",
                        boxShadow: "var(--os3d-control-soft-lift-stack)",
                      }}
                    >
                      <IconButton
                        size="small"
                        onClick={() => openContent(skill.name)}
                        sx={{
                          color: TEXT_COLOR.secondary,
                          width: 28,
                          height: 28,
                          "&:hover": {
                            color: TEXT_COLOR.primary,
                            backgroundColor:
                              "color-mix(in srgb, var(--foreground) 4%, transparent)",
                          },
                        }}
                        aria-label={t("skills.viewSkill", { name: skill.name })}
                      >
                        <VisibilityOutlined fontSize="small" />
                      </IconButton>
                    </Box>
                    <Switch
                      disabled={!canAccessProtectedApis}
                      checked={skill.enabled}
                      onChange={(_, checked) =>
                        handleToggleEnabled(skill.name, checked)
                      }
                      size="small"
                      inputProps={{
                        "aria-label": t(
                          skill.enabled
                            ? "skills.disableSkill"
                            : "skills.enableSkill",
                          { name: skill.name },
                        ),
                      }}
                      sx={{
                        ml: 0.125,
                        "& .MuiSwitch-switchBase": {
                          borderRadius: "var(--radius-control)",
                        },
                      }}
                    />
                  </Box>
                </Box>
              </ListItem>
            ))}
          </List>
        )}
      </SettingsSection>

      <OsWindowDialog
        open={!!contentName}
        onClose={closeContent}
        maxWidth="md"
        fullWidth
        icon={<Os3dIcon src={OS_ICON_NAV["/skills"]} sx={{ width: 20, height: 20 }} />}
        title={contentName ? humanizeSkillName(contentName) : ""}
        subtitle={contentName ?? undefined}
        closeLabel={t("settings.close")}
        paperSx={{ maxHeight: "min(86vh, 800px)" }}
        bodySx={{ overflowY: "auto", px: { xs: 2.5, sm: 3.5 }, py: 2.5 }}
        footer={
          <Box sx={{ ...DIALOG_FOOTER_GUTTER_WIDE_SX, display: "flex", justifyContent: "flex-end", borderTop: "1px solid color-mix(in srgb, var(--border) 50%, transparent)", bgcolor: "color-mix(in srgb, var(--surface) 40%, transparent)" }}>
            <Button variant="outlined" onClick={closeContent}>
              {t("settings.close")}
            </Button>
          </Box>
        }
      >
        {contentLoading ? (
          <Box sx={{ py: 6, display: "flex", justifyContent: "center" }}>
            <CircularProgress size={30} />
          </Box>
        ) : (
          <ChatMarkdownMessage markdown={skillContent} />
        )}
      </OsWindowDialog>
    </Box>
  );
}
