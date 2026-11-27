import { useEffect, useMemo, useState } from "react";
import Box from "@mui/material/Box";
import Stack from "@mui/material/Stack";
import Typography from "@mui/material/Typography";
import { useTranslation } from "react-i18next";
import { useAppPreferences } from "../hooks/useAppPreferences";

const TICKS = Array.from({ length: 60 }, (_, index) => index);

export interface QuartzClockWidgetProps {
  wallClockTrusted?: boolean;
  onClick?: () => void;
}

export function QuartzClockWidget({ wallClockTrusted, onClick }: QuartzClockWidgetProps) {
  const { t } = useTranslation();
  const { language } = useAppPreferences();
  const [now, setNow] = useState<Date>(() => new Date());

  useEffect(() => {
    const timer = window.setInterval(() => {
      setNow(new Date());
    }, 1000);
    return () => window.clearInterval(timer);
  }, []);

  const seconds = now.getSeconds();
  const minutes = now.getMinutes();
  const hours = now.getHours() % 12;

  const secondDeg = seconds * 6;
  const minuteDeg = minutes * 6 + seconds * 0.1;
  const hourDeg = hours * 30 + minutes * 0.5;

  const { weekdayText, dateText, timeText } = useMemo(() => {
    const weekdayFmt = new Intl.DateTimeFormat(language, { weekday: "long" });
    const dateFmt = new Intl.DateTimeFormat(language, { month: "short", day: "numeric" });
    const hh = String(now.getHours()).padStart(2, "0");
    const mm = String(now.getMinutes()).padStart(2, "0");
    const ss = String(now.getSeconds()).padStart(2, "0");
    return {
      weekdayText: weekdayFmt.format(now),
      dateText: dateFmt.format(now),
      timeText: `${hh}:${mm}:${ss}`,
    };
  }, [language, now]);

  return (
    <Box
      component="button"
      type="button"
      onClick={onClick}
      sx={{
        width: 288,
        p: 2,
        borderRadius: "22px",
        bgcolor: "var(--card-glass)",
        border: "1px solid var(--card-glass-border)",
        boxShadow: "var(--card-glass-shadow)",
        backdropFilter: "blur(32px) saturate(175%)",
        WebkitBackdropFilter: "blur(32px) saturate(175%)",
        display: "flex",
        alignItems: "center",
        gap: 2,
        textAlign: "left",
        font: "inherit",
        color: "inherit",
        appearance: "none",
        cursor: onClick ? "pointer" : "default",
        transition: "transform 180ms ease",
        "&:hover": onClick ? { transform: "translateY(-2px)" } : undefined,
      }}
    >
      <Box
        sx={{
          width: 108,
          height: 108,
          borderRadius: "50%",
          flexShrink: 0,
          bgcolor: "var(--window-group-surface)",
          boxShadow: [
            "inset 0 2px 5px rgba(15, 23, 42, 0.08)",
            "inset 0 1px 0 rgba(255, 255, 255, 0.85)",
            "0 4px 12px -4px rgba(15, 23, 42, 0.10)",
          ].join(", "),
          display: "grid",
          placeItems: "center",
        }}
      >
        <svg viewBox="0 0 100 100" width="100" height="100" aria-hidden="true">
          {TICKS.map((tick) => {
            const isHour = tick % 5 === 0;
            const isQuarter = tick % 15 === 0;
            return (
              <line
                key={tick}
                x1="50"
                y1={isQuarter ? "6.5" : isHour ? "7.5" : "8.5"}
                x2="50"
                y2={isQuarter ? "14.5" : isHour ? "13" : "11"}
                stroke={isHour ? "var(--text-primary)" : "var(--text-tertiary)"}
                strokeOpacity={isHour ? 0.82 : 0.4}
                strokeWidth={isQuarter ? 2.1 : isHour ? 1.5 : 0.8}
                strokeLinecap="round"
                transform={`rotate(${tick * 6} 50 50)`}
              />
            );
          })}
          <text
            x="50"
            y="29"
            textAnchor="middle"
            fill="var(--text-tertiary)"
            fontSize="5.2"
            fontWeight="700"
            letterSpacing="0.16em"
            style={{ fontFamily: "var(--font-brand)" }}
          >
            BEETLE
          </text>
          <line
            x1="50"
            y1="54"
            x2="50"
            y2="26"
            stroke="var(--text-primary)"
            strokeWidth="3.2"
            strokeLinecap="round"
            transform={`rotate(${hourDeg} 50 50)`}
          />
          <line
            x1="50"
            y1="56"
            x2="50"
            y2="16.5"
            stroke="var(--text-primary)"
            strokeWidth="2.1"
            strokeLinecap="round"
            transform={`rotate(${minuteDeg} 50 50)`}
          />
          <g transform={`rotate(${secondDeg} 50 50)`}>
            <line
              x1="50"
              y1="61"
              x2="50"
              y2="13"
              stroke="#e03e36"
              strokeWidth="1.25"
              strokeLinecap="round"
            />
            <circle cx="50" cy="50" r="3.1" fill="#e03e36" />
            <circle cx="50" cy="50" r="1.2" fill="#ffffff" />
          </g>
        </svg>
      </Box>

      <Stack spacing={0.55} sx={{ minWidth: 0, flex: 1 }}>
        <Typography sx={{ fontSize: "0.74rem", fontWeight: 600, color: "var(--primary)", letterSpacing: "0.02em" }}>
          {weekdayText}
        </Typography>
        <Typography sx={{ fontSize: "1.28rem", fontWeight: 700, lineHeight: 1.15, letterSpacing: "-0.02em" }}>
          {dateText}
        </Typography>
        <Typography sx={{ fontFamily: "var(--font-mono)", fontSize: "0.86rem", fontWeight: 600, color: "var(--text-secondary)", letterSpacing: "0.03em" }}>
          {timeText}
        </Typography>
        <Stack direction="row" spacing={0.65} alignItems="center" sx={{ pt: 0.35 }}>
          <Box
            sx={{
              width: 6.5,
              height: 6.5,
              borderRadius: "50%",
              bgcolor: wallClockTrusted ? "var(--semantic-success)" : "var(--text-tertiary)",
            }}
          />
          <Typography noWrap sx={{ fontSize: "0.68rem", fontWeight: 600, color: "var(--text-tertiary)" }}>
            {wallClockTrusted ? t("settings.clockNtpSynced") : t("settings.clockLocalTime")}
          </Typography>
        </Stack>
      </Stack>
    </Box>
  );
}
