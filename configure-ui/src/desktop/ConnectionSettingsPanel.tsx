import { useEffect, useRef, useState } from "react";
import Box from "@mui/material/Box";
import Button from "@mui/material/Button";
import Stack from "@mui/material/Stack";
import TextField from "@mui/material/TextField";
import Typography from "@mui/material/Typography";
import { useTranslation } from "react-i18next";
import { DeviceAccessCard } from "../components/DeviceAccessCard";
import { FormFieldStack, FormGrid, FormSectionSub } from "../components/form";
import { Os3dIcon } from "../components/Os3dIcon";
import { SettingsSection } from "../components/SettingsSection";
import { OS_ICON_DASHBOARD } from "../config/osIcons";
import { useDevice } from "../hooks/useDevice";
import { useDeviceApi } from "../hooks/useDeviceApi";
import { useRevealedPassword } from "../hooks/useRevealedPassword";
import { useToast } from "../hooks/useToast";
import { useUnsaved } from "../hooks/useUnsaved";
import {
  DEFAULT_DEVICE_BASE_URL,
  deriveDeviceAccessStage,
  normalizeDeviceUrl,
} from "../pages/deviceAccessFlow";
import { useDesktopWindows } from "./desktopWindowContext";

const CONNECTION_DIRTY_OWNER = "settings-connection-panel";

export function ConnectionSettingsPanel() {
  const { t } = useTranslation();
  const { openWindow } = useDesktopWindows();
  const { setDirtyFor, clearDirtyFor } = useUnsaved();
  const { baseUrl, pairingCode, setBaseUrl, setPairingCode } = useDevice();
  const { api, appMode } = useDeviceApi();
  const { showToast } = useToast();
  const pairingReveal = useRevealedPassword();

  const [urlInput, setUrlInput] = useState(baseUrl || DEFAULT_DEVICE_BASE_URL);
  const [codeInput, setCodeInput] = useState(pairingCode ?? "");
  const [probing, setProbing] = useState(false);

  const sessionKey = `${baseUrl ?? ""}\0${pairingCode ?? ""}`;
  const prevKeyRef = useRef(sessionKey);
  useEffect(() => {
    if (sessionKey === prevKeyRef.current) return;
    prevKeyRef.current = sessionKey;
    const nextUrl = baseUrl || DEFAULT_DEVICE_BASE_URL;
    const nextCode = pairingCode ?? "";
    queueMicrotask(() => {
      setUrlInput(nextUrl);
      setCodeInput(nextCode);
    });
  }, [baseUrl, pairingCode, sessionKey]);

  const isDirty =
    normalizeDeviceUrl(urlInput) !== normalizeDeviceUrl(baseUrl ?? "") ||
    codeInput.trim() !== (pairingCode ?? "").trim();

  useEffect(() => {
    const ready = deriveDeviceAccessStage(appMode) === "ready";
    setDirtyFor(CONNECTION_DIRTY_OWNER, ready && isDirty);
    return () => clearDirtyFor(CONNECTION_DIRTY_OWNER);
  }, [appMode, clearDirtyFor, isDirty, setDirtyFor]);

  if (deriveDeviceAccessStage(appMode) !== "ready") {
    return <DeviceAccessCard />;
  }

  const handleSave = () => {
    setBaseUrl(normalizeDeviceUrl(urlInput));
    setPairingCode(codeInput.trim());
    showToast(t("common.saveOk"), { variant: "success" });
  };

  const handleProbe = async () => {
    setProbing(true);
    const res = await api.device.probe(normalizeDeviceUrl(urlInput));
    setProbing(false);
    if (res.ok) showToast(t("device.probeOk"), { variant: "success" });
    else showToast(`${t("device.probeFail")}: ${res.error || t("common.error")}`, { variant: "error" });
  };

  return (
    <SettingsSection
      pinHeader
      icon={<Os3dIcon src={OS_ICON_DASHBOARD.connection} />}
      label={t("device.sectionConnection")}
      description={t("device.sectionConnectionDesc")}
    >
      <FormFieldStack>
        <FormSectionSub title={t("device.sectionConnection")}>
          <Stack spacing={2.25}>
            <FormGrid>
              <TextField
                label={t("device.baseUrlLabel")}
                placeholder={t("device.baseUrlPlaceholder")}
                value={urlInput}
                onChange={(e) => setUrlInput(e.target.value)}
                fullWidth
                slotProps={{ htmlInput: { style: { fontFamily: "var(--font-mono)" } } }}
              />
              <TextField
                label={t("device.pairingCodeLabel")}
                placeholder={t("device.pairingCodePlaceholder")}
                value={codeInput}
                type={pairingReveal.type}
                onChange={(e) => setCodeInput(e.target.value)}
                fullWidth
                slotProps={{
                  htmlInput: {
                    maxLength: 6,
                    style: { fontFamily: "var(--font-mono)", letterSpacing: "0.2em" },
                    ...pairingReveal.inputProps,
                  },
                }}
              />
            </FormGrid>
            <Box sx={{ display: "flex", alignItems: "center", justifyContent: "space-between", flexWrap: "wrap", gap: 1.5 }}>
              <Typography sx={{ fontSize: "0.8rem", color: "var(--semantic-success)", fontWeight: 600 }}>
                ● {t("device.connected")} · {baseUrl}
              </Typography>
              <Stack direction="row" spacing={1.25}>
                <Button variant="outlined" size="small" disabled={probing} onClick={() => void handleProbe()}>
                  {probing ? t("device.probing") : t("device.probe")}
                </Button>
                <Button variant="contained" size="small" onClick={handleSave}>
                  {t("device.save")}
                </Button>
              </Stack>
            </Box>
          </Stack>
        </FormSectionSub>
        <Box sx={{ display: "flex", justifyContent: "flex-start", px: 0.5 }}>
          <Button
            variant="text"
            size="small"
            onClick={() => openWindow("flasher")}
            sx={{
              minHeight: 28,
              px: 1,
              fontSize: "0.78rem",
              fontWeight: 500,
              color: "var(--text-tertiary)",
              "&:hover": { color: "var(--primary)", bgcolor: "transparent" },
            }}
          >
            {t("settings.menuFlashFirmware")}
          </Button>
        </Box>
      </FormFieldStack>
    </SettingsSection>
  );
}
