import { useEffect, useMemo, useRef, useState } from "react";
import Box from "@mui/material/Box";
import Stack from "@mui/material/Stack";
import Typography from "@mui/material/Typography";
import AutoAwesomeRoundedIcon from "@mui/icons-material/AutoAwesomeRounded";
import SearchRoundedIcon from "@mui/icons-material/SearchRounded";
import SubdirectoryArrowLeftRoundedIcon from "@mui/icons-material/SubdirectoryArrowLeftRounded";
import { useTranslation } from "react-i18next";
import { useAppPreferences } from "../hooks/useAppPreferences";
import { useDeviceApi } from "../hooks/useDeviceApi";
import { useDesktopWindows } from "./desktopWindowContext";
import type { SettingsSectionId } from "./windowTypes";

interface SpotlightEntry {
  id: string;
  label: string;
  keywords: string;
  requiresReady?: boolean;
  run: () => void;
}

export function DesktopSpotlightBar() {
  const { t } = useTranslation();
  const { desktopShowSpotlight } = useAppPreferences();
  const { appMode, deviceConnected } = useDeviceApi();
  const {
    focusedWindowId,
    openWindow,
    openSettingsSection,
    openMonitorSection,
    openExtensionsSection,
    launchChatWithPrompt,
  } = useDesktopWindows();

  const [query, setQuery] = useState("");
  const [summoned, setSummoned] = useState(false);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const ready = appMode === "ready" && deviceConnected;

  const visibleOnBareDesktop = desktopShowSpotlight && focusedWindowId === null;
  const visible = summoned || visibleOnBareDesktop;

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setSummoned((prev) => {
          const next = !prev;
          if (next) {
            window.setTimeout(() => inputRef.current?.focus(), 20);
          }
          return next;
        });
      } else if (e.key === "Escape" && summoned) {
        setSummoned(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [summoned]);

  const entries = useMemo<SpotlightEntry[]>(() => {
    const jumpSetting = (id: SettingsSectionId, label: string, keywords: string, requiresReady = true): SpotlightEntry => ({
      id: `setting-${id}`,
      label,
      keywords,
      requiresReady,
      run: () => openSettingsSection(id),
    });
    return [
      jumpSetting("connection", t("device.pageTitle"), "connection ip pairing 连接 配对 设备地址", false),
      jumpSetting("wifi", t("config.wifi"), "wifi network proxy 网络 代理 无线"),
      jumpSetting("appearance", t("settings.themeMode"), "theme dark light appearance 主题 深色 浅色 外观", false),
      jumpSetting("dock", t("settings.dockSection"), "dock taskbar clock spotlight 托盘 程序坞 石英钟 桌面", false),
      jumpSetting("ai", t("nav.aiConfig"), "ai llm model openai claude 模型 大模型"),
      jumpSetting("channels", t("nav.channelsConfig"), "qq telegram feishu dingtalk wecom 通道 机器人"),
      jumpSetting("accounts", t("nav.accounts"), "account key token 账户 密钥 凭证"),
      jumpSetting("display", t("deviceConfig.tabDisplay"), "display screen lcd oled 屏幕 显示"),
      jumpSetting("audio", t("deviceConfig.tabAudio"), "audio mic speaker voice 音频 麦克风 喇叭 语音"),
      jumpSetting("buses", t("deviceConfig.tabBuses"), "bus i2c spi 总线"),
      jumpSetting("gpio", t("deviceConfig.tabGpioDevices"), "gpio pin led relay 引脚 硬件"),
      { id: "ext-skills", label: t("nav.skills"), keywords: "skill prompt 技能", requiresReady: true, run: () => openExtensionsSection("skills") },
      { id: "ext-tools", label: t("nav.tools"), keywords: "tool mcp 工具", requiresReady: true, run: () => openExtensionsSection("tools") },
      { id: "mon-logs", label: t("nav.systemLogs"), keywords: "log health diagnose 日志 运行记录 诊断", requiresReady: true, run: () => openMonitorSection("logs") },
    ];
  }, [openExtensionsSection, openMonitorSection, openSettingsSection, t]);

  const trimmed = query.trim();
  const matchedEntries = useMemo(() => {
    if (!trimmed) return [];
    const needle = trimmed.toLowerCase();
    return entries
      .filter((item) => (!item.requiresReady || ready) && `${item.label} ${item.keywords}`.toLowerCase().includes(needle))
      .slice(0, 4);
  }, [entries, ready, trimmed]);

  const executeSelection = (fn: () => void) => {
    setQuery("");
    setSummoned(false);
    fn();
  };

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!trimmed) return;
    if (ready) {
      executeSelection(() => launchChatWithPrompt(trimmed));
      return;
    }
    if (matchedEntries[0]) {
      executeSelection(matchedEntries[0].run);
    }
  };

  if (!visible) return null;

  return (
    <>
      {summoned ? (
        <Box
          onClick={() => setSummoned(false)}
          sx={{ position: "fixed", inset: 0, zIndex: 1090, bgcolor: "rgba(15, 23, 42, 0.12)", backdropFilter: "blur(3px)" }}
        />
      ) : null}
      <Box
        sx={{
          position: summoned ? "fixed" : "absolute",
          top: summoned ? "18%" : "24%",
          left: "50%",
          transform: "translateX(-50%)",
          width: "min(540px, calc(100% - 48px))",
          zIndex: summoned ? 1100 : 2,
          display: { xs: summoned ? "block" : "none", md: "block" },
        }}
      >
        <Box
          component="form"
          onSubmit={handleSubmit}
          sx={{
            display: "flex",
            alignItems: "center",
            gap: 1.25,
            px: 2,
            height: 52,
            borderRadius: "18px",
            bgcolor: "var(--card-glass)",
            border: "1px solid var(--card-glass-border)",
            boxShadow: "var(--card-glass-shadow)",
            backdropFilter: "blur(36px) saturate(180%)",
            WebkitBackdropFilter: "blur(36px) saturate(180%)",
          }}
        >
          <SearchRoundedIcon sx={{ fontSize: 21, color: "var(--primary)", flexShrink: 0 }} />
          <Box
            component="input"
            ref={inputRef}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={t("settings.spotlightPlaceholder")}
            aria-label={t("settings.spotlightPlaceholder")}
            sx={{
              flex: 1,
              minWidth: 0,
              border: "none",
              outline: "none",
              bgcolor: "transparent",
              color: "var(--text-primary)",
              font: "inherit",
              fontSize: "0.94rem",
              "&::placeholder": { color: "var(--text-tertiary)" },
            }}
          />
          <Box sx={{ px: 0.85, py: 0.3, borderRadius: "7px", bgcolor: "var(--window-group-surface)", fontFamily: "var(--font-mono)", fontSize: "0.68rem", fontWeight: 600, color: "var(--text-tertiary)", flexShrink: 0 }}>
            ⌘K
          </Box>
        </Box>

        {trimmed ? (
          <Stack spacing={0.5} sx={{ mt: 1, p: 0.85, borderRadius: "16px", bgcolor: "var(--dialog-glass)", border: "1px solid var(--card-glass-border)", boxShadow: "var(--card-glass-shadow)", backdropFilter: "blur(36px) saturate(180%)" }}>
            {ready ? (
              <Box component="button" type="button" onClick={() => executeSelection(() => launchChatWithPrompt(trimmed))} sx={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 1, px: 1.5, py: 1, border: "none", borderRadius: "11px", bgcolor: "color-mix(in srgb, var(--primary) 11%, transparent)", color: "var(--primary)", cursor: "pointer", font: "inherit", textAlign: "left" }}>
                <Stack direction="row" spacing={1} alignItems="center" sx={{ minWidth: 0 }}>
                  <AutoAwesomeRoundedIcon sx={{ fontSize: 17, flexShrink: 0 }} />
                  <Typography noWrap sx={{ fontSize: "0.84rem", fontWeight: 600 }}>{t("settings.spotlightAskAction", { query: trimmed })}</Typography>
                </Stack>
                <SubdirectoryArrowLeftRoundedIcon sx={{ fontSize: 15, opacity: 0.75, flexShrink: 0 }} />
              </Box>
            ) : null}
            {matchedEntries.map((entry) => (
              <Box key={entry.id} component="button" type="button" onClick={() => executeSelection(entry.run)} sx={{ display: "flex", alignItems: "center", justifyContent: "space-between", px: 1.5, py: 0.85, border: "none", borderRadius: "10px", bgcolor: "transparent", color: "var(--text-primary)", cursor: "pointer", font: "inherit", textAlign: "left", "&:hover": { bgcolor: "color-mix(in srgb, var(--foreground) 5%, transparent)" } }}>
                <Typography sx={{ fontSize: "0.83rem", fontWeight: 500 }}>{entry.label}</Typography>
                <Typography sx={{ fontSize: "0.7rem", color: "var(--text-tertiary)" }}>{t("settings.spotlightOpenSetting")}</Typography>
              </Box>
            ))}
          </Stack>
        ) : !summoned ? (
          <Stack direction="row" spacing={1} justifyContent="center" sx={{ mt: 1.4, flexWrap: "wrap", rowGap: 0.8 }}>
            {[
              ...(ready ? [{ label: t("chat.title"), run: () => openWindow("chat") }] : []),
              { label: t("config.wifi"), run: () => (ready ? openSettingsSection("wifi") : openSettingsSection("connection")) },
              { label: t("nav.aiConfig"), run: () => (ready ? openSettingsSection("ai") : openSettingsSection("connection")) },
              ...(ready ? [{ label: t("nav.systemLogs"), run: () => openMonitorSection("logs") }] : [{ label: t("settings.dockSection"), run: () => openSettingsSection("dock") }]),
            ].map((chip) => (
              <Box key={chip.label} component="button" type="button" onClick={chip.run} sx={{ px: 1.4, py: 0.5, borderRadius: "999px", border: "1px solid var(--card-glass-border)", bgcolor: "var(--card-glass)", backdropFilter: "blur(24px)", color: "var(--text-secondary)", fontSize: "0.75rem", fontWeight: 600, font: "inherit", cursor: "pointer", transition: "transform 150ms ease, color 150ms ease", "&:hover": { color: "var(--primary)", transform: "translateY(-1px)" } }}>
                {chip.label}
              </Box>
            ))}
          </Stack>
        ) : null}
      </Box>
    </>
  );
}
