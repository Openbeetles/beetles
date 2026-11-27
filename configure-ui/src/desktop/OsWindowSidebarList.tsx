import { useMemo, useState, type ReactNode } from "react";
import Box from "@mui/material/Box";
import InputAdornment from "@mui/material/InputAdornment";
import Stack from "@mui/material/Stack";
import TextField from "@mui/material/TextField";
import Typography from "@mui/material/Typography";
import SearchRounded from "@mui/icons-material/SearchRounded";
import { Os3dIcon } from "../components/Os3dIcon";

export interface OsSidebarItem<T extends string> {
  id: T;
  label: string;
  iconSrc: string;
  group?: string;
  disabled?: boolean;
}

export interface OsWindowSidebarListProps<T extends string> {
  items: OsSidebarItem<T>[];
  activeId: T;
  onSelect: (id: T) => void;
  searchable?: boolean;
  searchPlaceholder?: string;
  topCard?: ReactNode;
}

export function OsWindowSidebarList<T extends string>({
  items,
  activeId,
  onSelect,
  searchable = false,
  searchPlaceholder = "Search",
  topCard,
}: OsWindowSidebarListProps<T>) {
  const [query, setQuery] = useState("");

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return items;
    return items.filter((item) => item.label.toLowerCase().includes(q));
  }, [items, query]);

  return (
    <Box sx={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column", overflow: "hidden" }}>
      {searchable ? (
        <Box sx={{ px: 1.75, pb: 1.25, flexShrink: 0 }}>
          <TextField
            hiddenLabel
            size="small"
            fullWidth
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={searchPlaceholder}
            sx={{
              "& .MuiOutlinedInput-root": {
                minHeight: 33,
                borderRadius: "10px",
                bgcolor: "var(--window-group-surface)",
                boxShadow: "0 1px 2px rgba(15, 23, 42, 0.03)",
                "& .MuiOutlinedInput-notchedOutline": { borderColor: "var(--card-glass-border)" },
                "&:hover .MuiOutlinedInput-notchedOutline": {
                  borderColor: "var(--outlined-border-hover)",
                },
                "&.Mui-focused": {
                  bgcolor: "var(--card)",
                  "& .MuiOutlinedInput-notchedOutline": {
                    borderColor: "color-mix(in srgb, var(--primary) 50%, transparent)",
                  },
                },
              },
            }}
            slotProps={{
              input: {
                startAdornment: (
                  <InputAdornment position="start" sx={{ mr: 0.5 }}>
                    <SearchRounded sx={{ fontSize: 16, color: "var(--text-tertiary)" }} />
                  </InputAdornment>
                ),
              },
            }}
          />
        </Box>
      ) : null}

      {topCard ? <Box sx={{ px: 1.5, pb: 1.25, flexShrink: 0 }}>{topCard}</Box> : null}

      <Stack
        sx={{
          flex: 1,
          minHeight: 0,
          overflowY: "auto",
          overflowX: "hidden",
          px: 1.25,
          pb: 1.75,
          flexDirection: { xs: "row", md: "column" },
          gap: 0.35,
          scrollbarWidth: "thin",
        }}
      >
        {filtered.map((item, idx) => {
          const prevGroup = idx > 0 ? filtered[idx - 1]?.group : item.group;
          const showGroupGap = idx > 0 && item.group !== prevGroup;
          const selected = item.id === activeId;
          return (
            <Box key={item.id} sx={{ mt: { xs: 0, md: showGroupGap ? 1.35 : 0 }, flexShrink: 0 }}>
              <Box
                component="button"
                type="button"
                onClick={() => onSelect(item.id)}
                aria-current={selected ? "page" : undefined}
                sx={{
                  width: { xs: "auto", md: "100%" },
                  display: "flex",
                  alignItems: "center",
                  gap: 1.15,
                  px: 1.15,
                  py: 0.75,
                  border: "none",
                  borderRadius: "9px",
                  cursor: item.disabled ? "not-allowed" : "pointer",
                  opacity: item.disabled ? 0.45 : 1,
                  appearance: "none",
                  textAlign: "left",
                  font: "inherit",
                  bgcolor: selected ? "var(--primary)" : "transparent",
                  color: selected ? "var(--primary-fg)" : "var(--text-primary)",
                  boxShadow: selected
                    ? "0 4px 12px -4px color-mix(in srgb, var(--primary) 45%, transparent)"
                    : "none",
                  transition: "background-color 120ms ease, color 120ms ease",
                  "&:hover": selected || item.disabled
                    ? {}
                    : { bgcolor: "color-mix(in srgb, var(--foreground) 5.5%, transparent)" },
                }}
              >
                <Box
                  sx={{
                    width: 26,
                    height: 26,
                    borderRadius: "7px",
                    display: "grid",
                    placeItems: "center",
                    flexShrink: 0,
                    bgcolor: selected
                      ? "rgba(255, 255, 255, 0.22)"
                      : "color-mix(in srgb, var(--window-group-surface) 82%, transparent)",
                  }}
                >
                  <Os3dIcon src={item.iconSrc} variant="inline" sx={{ width: 20, height: 20 }} />
                </Box>
                <Typography
                  noWrap
                  sx={{
                    fontSize: "0.84rem",
                    fontWeight: selected ? 600 : 500,
                    color: "inherit",
                    lineHeight: 1.25,
                  }}
                >
                  {item.label}
                </Typography>
              </Box>
            </Box>
          );
        })}
      </Stack>
    </Box>
  );
}
