import { createElement } from 'react'
import { createTheme } from '@mui/material'
import {
  BRAND_COLORS,
  getThemeTokens,
  LAYOUT_TOKENS,
  SEMANTIC_COLORS,
  THEME_BRAND_KEYS,
  type ThemeBrand,
  type ThemeMode,
} from '../config/themeTokens'
import { CONTENT_MAX_WIDTH } from '../config/layout'
import {
  OsCheckboxCheckedIcon,
  OsCheckboxIcon,
  OsCheckboxIndeterminateIcon,
  OsRadioCheckedIcon,
  OsRadioIcon,
} from './osFormControlIcons'
import { os3dRootCssVars } from './os3dLanguage'

const R = LAYOUT_TOKENS.radiusControl
const R_CARD = LAYOUT_TOKENS.radiusCard
const R_CHIP = LAYOUT_TOKENS.radiusChip

/** 预留：卡片内图片不再做 hover 缩放，避免无意义动效 */
export const cardImageHoverSx = {} as const

export function createAppTheme(
  mode: ThemeMode,
  brand: ThemeBrand,
  options?: { reducedAtmosphere?: boolean },
) {
  const tokens = getThemeTokens(mode, brand)
  const reducedAtmosphere = options?.reducedAtmosphere === true

  return createTheme({
    cssVariables: true,
    breakpoints: {
      values: {
        xs: 0,
        sm: 600,
        md: 900,
        lg: CONTENT_MAX_WIDTH,
        xl: 1536,
      },
    },
    palette: {
      mode,
      primary: {
        main: tokens.primary,
        contrastText: tokens.primaryFg,
      },
      secondary: {
        main: tokens.accent,
      },
      background: {
        default: tokens.background,
        paper: tokens.card,
      },
      text: {
        primary: tokens.foreground,
        secondary: tokens.muted,
      },
      divider: tokens.border,
    },
    shape: {
      borderRadius: R,
    },
    typography: {
      fontFamily: 'var(--font-sans)',
      /** 与 `--font-size-body` 对齐（16px），rem 组件尺寸一致 */
      fontSize: 16,
      h1: {
        fontSize: LAYOUT_TOKENS.fontSizeH1,
        fontWeight: 700,
        letterSpacing: LAYOUT_TOKENS.letterSpacingDisplay,
        lineHeight: LAYOUT_TOKENS.lineHeightTight,
      },
      h2: {
        fontSize: LAYOUT_TOKENS.fontSizeH2,
        fontWeight: 700,
        letterSpacing: LAYOUT_TOKENS.letterSpacingTighter,
        lineHeight: LAYOUT_TOKENS.lineHeightTight,
      },
      h3: {
        fontSize: LAYOUT_TOKENS.fontSizeH3,
        fontWeight: 700,
        letterSpacing: LAYOUT_TOKENS.letterSpacingTight,
        lineHeight: LAYOUT_TOKENS.lineHeightSnug,
      },
      h4: {
        fontSize: LAYOUT_TOKENS.fontSizeH4,
        fontWeight: 700,
        letterSpacing: '-0.02em',
        lineHeight: LAYOUT_TOKENS.lineHeightSnug,
      },
      h5: {
        fontSize: LAYOUT_TOKENS.fontSizeBodyLg,
        fontWeight: 600,
        letterSpacing: '-0.015em',
        lineHeight: LAYOUT_TOKENS.lineHeightSnug,
      },
      h6: {
        fontSize: LAYOUT_TOKENS.fontSizeH4,
        fontWeight: 600,
        letterSpacing: '-0.01em',
        lineHeight: LAYOUT_TOKENS.lineHeightSnug,
      },
      subtitle1: {
        fontSize: LAYOUT_TOKENS.fontSizeBody,
        fontWeight: 500,
        lineHeight: LAYOUT_TOKENS.lineHeightNormal,
      },
      subtitle2: {
        fontSize: LAYOUT_TOKENS.fontSizeBodySm,
        fontWeight: 600,
        lineHeight: LAYOUT_TOKENS.lineHeightSnug,
      },
      body1: {
        fontSize: LAYOUT_TOKENS.fontSizeBody,
        fontWeight: 400,
        lineHeight: LAYOUT_TOKENS.lineHeightRelaxed,
      },
      body2: {
        fontSize: LAYOUT_TOKENS.fontSizeBodySm,
        fontWeight: 400,
        lineHeight: LAYOUT_TOKENS.lineHeightNormal,
      },
      caption: {
        fontSize: LAYOUT_TOKENS.fontSizeCaption,
        fontWeight: 400,
        lineHeight: LAYOUT_TOKENS.lineHeightNormal,
      },
      button: { fontWeight: 600 },
    },
    components: {
      MuiCssBaseline: {
        styleOverrides: {
          ':root': {
            '--font-brand':
              "'Audiowide', 'IBM Plex Sans', -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif",
            scrollBehavior: 'smooth',
            '--background': tokens.background,
            '--foreground': tokens.foreground,
            '--card': tokens.card,
            '--surface': tokens.surface,
            '--muted': tokens.muted,
            '--border': tokens.border,
            '--form-group-well':
              mode === 'light'
                ? 'rgba(240, 245, 252, 0.65)'
                : 'rgba(255, 255, 255, 0.04)',
            '--input-surface':
              mode === 'light'
                ? 'rgba(255, 255, 255, 0.96)'
                : 'rgba(15, 23, 42, 0.42)',
            '--input-idle-well':
              mode === 'light'
                ? 'rgba(236, 242, 251, 0.72)'
                : 'rgba(0, 0, 0, 0.24)',
            '--form-outline-rest':
              mode === 'light'
                ? 'rgba(148, 163, 184, 0.16)'
                : 'rgba(255, 255, 255, 0.075)',
            '--outlined-border-rest':
              mode === 'light'
                ? 'rgba(148, 163, 184, 0.28)'
                : 'rgba(255, 255, 255, 0.10)',
            '--outlined-border-hover':
              mode === 'light'
                ? 'color-mix(in srgb, var(--primary) 32%, transparent)'
                : 'color-mix(in srgb, var(--primary) 42%, transparent)',
            '--primary': tokens.primary,
            '--primary-soft': tokens.primarySoft,
            '--primary-fg': tokens.primaryFg,
            '--accent': tokens.accent,
            '--image-overlay': tokens.imageOverlay,
            '--overlay': tokens.overlay,
            '--app-bar-glass': tokens.appBarGlass,
            '--backdrop-overlay': tokens.backdropOverlay,
            '--glass-blur': tokens.glassBlur,
            '--transition-duration': tokens.transitionDuration,
            '--transition-duration-emphasized': tokens.transitionDurationEmphasized,
            '--radius-control': `${LAYOUT_TOKENS.radiusControl}px`,
            '--radius-card': `${LAYOUT_TOKENS.radiusCard}px`,
            '--radius-chip': `${LAYOUT_TOKENS.radiusChip}px`,
            '--foreground-soft': tokens.foregroundSoft,
            /**
             * 文字色阶（与 `foreground` / `foreground-soft` / `muted` 对齐，命名便于组件统一引用）。
             * Text hierarchy aliases for consistent Typography `color`.
             */
            '--text-primary': tokens.foreground,
            '--text-secondary': tokens.foregroundSoft,
            '--text-tertiary': tokens.muted,
            '--border-subtle': tokens.borderSubtle,
            '--ease-emphasized': LAYOUT_TOKENS.easeEmphasized,
            '--ease-out-smooth': LAYOUT_TOKENS.easeOutSmooth,
            '--focus-ring-width': `${LAYOUT_TOKENS.focusRingWidth}px`,
            '--focus-ring-offset': `${LAYOUT_TOKENS.focusRingOffset}px`,
            '--hero-title-font-size': LAYOUT_TOKENS.heroTitleFontSize,
            '--hero-subtitle-font-size': LAYOUT_TOKENS.heroSubtitleFontSize,
            '--hero-spacing-y': LAYOUT_TOKENS.heroSpacingY,
            '--hero-accent-width': `${LAYOUT_TOKENS.heroAccentWidth}px`,
            '--hero-accent-height': `${LAYOUT_TOKENS.heroAccentHeight}px`,
            '--stagger-step-ms': `${LAYOUT_TOKENS.staggerStepMs}ms`,
            '--radius-search-pill': `${LAYOUT_TOKENS.radiusSearchPill}px`,
            /** 全圆角（pill 按钮、状态 chip）；与 `radiusSearchPill` 同语义，便于组件直写 */
            '--radius-full': '9999px',
            /** 列表行、横幅底边等弱分割线与 SettingsRow 一致 */
            '--divider-row':
              '1px solid color-mix(in srgb, var(--border) 10%, transparent)',
            '--accent-line-width': `${LAYOUT_TOKENS.accentLineWidth}px`,
            '--card-accent-line-width': `${LAYOUT_TOKENS.cardAccentLineWidth}px`,
            '--icon-size-sm': `${LAYOUT_TOKENS.iconSizeSm}px`,
            '--icon-size-md': `${LAYOUT_TOKENS.iconSizeMd}px`,
            '--icon-size-lg': `${LAYOUT_TOKENS.iconSizeLg}px`,
            '--icon-container-sm': `${LAYOUT_TOKENS.iconContainerSm}px`,
            '--icon-container-md': `${LAYOUT_TOKENS.iconContainerMd}px`,
            '--icon-container-lg': `${LAYOUT_TOKENS.iconContainerLg}px`,
            '--icon-container-xl': `${LAYOUT_TOKENS.iconContainerXl}px`,
            '--dot-size': `${LAYOUT_TOKENS.dotSizePx}px`,
            '--dot-decoration': `${LAYOUT_TOKENS.dotDecorationPx}px`,
            '--accent-line-height': `${LAYOUT_TOKENS.accentLineHeight}px`,
            '--accent-line-short-width': `${LAYOUT_TOKENS.accentLineShortWidth}px`,
            '--accent-line-long-width': `${LAYOUT_TOKENS.accentLineLongWidth}px`,
            '--indicator-dot-size': `${LAYOUT_TOKENS.indicatorDotSizePx}px`,
            '--indicator-dot-active-width': `${LAYOUT_TOKENS.indicatorDotActiveWidthPx}px`,
            '--carousel-slide-duration': `${LAYOUT_TOKENS.carouselSlideDurationMs}ms`,
            '--carousel-overlap': `${LAYOUT_TOKENS.carouselOverlapPx}px`,
            '--overlay-backdrop-blur': `${LAYOUT_TOKENS.overlayBackdropBlurPx}px`,
            '--shell-chrome-blur': '20px',
            '--status-overlay-card-max': `${LAYOUT_TOKENS.statusOverlayCardMaxPx}px`,
            '--status-overlay-card-inset': `${LAYOUT_TOKENS.statusOverlayCardInsetPx}px`,
            '--page-header-accent-width': `${LAYOUT_TOKENS.pageHeaderAccentBarWidthPx}px`,
            '--dialog-narrow-max-width': `${LAYOUT_TOKENS.dialogNarrowMaxWidthPx}px`,
            '--hover-lift-y': `${LAYOUT_TOKENS.hoverLiftY}px`,
            '--hover-shift-x': `${LAYOUT_TOKENS.hoverShiftX}px`,
            '--letter-spacing-display': LAYOUT_TOKENS.letterSpacingDisplay,
            '--letter-spacing-tighter': LAYOUT_TOKENS.letterSpacingTighter,
            '--letter-spacing-tight': LAYOUT_TOKENS.letterSpacingTight,
            '--letter-spacing-label': LAYOUT_TOKENS.letterSpacingLabel,
            '--letter-spacing-small': LAYOUT_TOKENS.letterSpacingSmall,
            '--letter-spacing-brand': LAYOUT_TOKENS.letterSpacingBrand,
            '--font-size-tiny': LAYOUT_TOKENS.fontSizeTiny,
            '--shadow-subtle': tokens.shadowSubtle,
            '--shadow-card': tokens.shadowSubtle,
            '--shadow-card-hover': tokens.shadowCardHover,
            /** 顶栏：不外投阴影，层次靠边框 + 磨砂哑光底（无背景渐变） */
            '--shadow-shell-titlebar': 'none',
            /** 侧栏：扁平，与主区靠右边框分隔（见 Layout） */
            '--shadow-shell-rail': 'none',
            ...os3dRootCssVars(mode),
            /** 浮动面板（设置抽屉等）：无投影，靠左边框与主区分隔 */
            '--shadow-shell-floating': 'none',
            /**
             * 仪表盘卡毛玻璃（iOS 风格）：半透底 + 描边高光 + 轻阴影。
             * Dashboard card frosted glass — semi-transparent bg, white-glass border, soft lift.
             */
            '--card-glass':
              mode === 'light'
                ? 'rgba(255, 255, 255, 0.58)'
                : 'rgba(24, 30, 44, 0.62)',
            '--window-sidebar-glass':
              mode === 'light'
                ? 'rgba(238, 243, 250, 0.68)'
                : 'rgba(18, 23, 35, 0.72)',
            '--window-canvas-glass':
              mode === 'light'
                ? 'rgba(247, 250, 254, 0.86)'
                : 'rgba(22, 28, 42, 0.88)',
            '--window-group-surface':
              mode === 'light'
                ? 'rgba(255, 255, 255, 0.84)'
                : 'rgba(32, 40, 58, 0.72)',
            '--dock-glass':
              mode === 'light'
                ? 'rgba(255, 255, 255, 0.46)'
                : 'rgba(20, 26, 38, 0.54)',
            '--dialog-glass':
              mode === 'light'
                ? 'rgba(250, 252, 255, 0.92)'
                : 'rgba(22, 28, 42, 0.92)',
            '--card-glass-border':
              mode === 'light'
                ? 'rgba(255, 255, 255, 0.86)'
                : 'rgba(255, 255, 255, 0.11)',
            '--card-glass-shadow':
              mode === 'light'
                ? [
                    '0 24px 56px -20px rgba(15, 23, 42, 0.11)',
                    '0 6px 18px -6px rgba(15, 23, 42, 0.05)',
                    'inset 0 1px 0 rgba(255, 255, 255, 0.94)',
                  ].join(', ')
                : [
                    '0 28px 64px -18px rgba(0, 0, 0, 0.52)',
                    '0 8px 20px -6px rgba(0, 0, 0, 0.32)',
                    'inset 0 1px 0 rgba(255, 255, 255, 0.12)',
                  ].join(', '),
            /** 任务栏条带本身不外投；立体靠 `--os3d-chrome-taskbar-stack`（见 shellChromeSurface） */
            '--shadow-shell-taskbar': 'none',
            /** 开始菜单弹出层：扁平，不外投阴影（与壳层一致） */
            '--shadow-shell-start-flyout': 'none',
            '--font-mono': LAYOUT_TOKENS.fontMono,
            '--font-size-data-value': LAYOUT_TOKENS.fontSizeDataValue,
            '--badge-new': tokens.badgeNew,
            '--semantic-success': SEMANTIC_COLORS.success,
            '--semantic-danger': SEMANTIC_COLORS.danger,
            '--semantic-warning': SEMANTIC_COLORS.warning,
            '--warning': SEMANTIC_COLORS.warning,
            '--points': SEMANTIC_COLORS.points,
            '--font-size-display': LAYOUT_TOKENS.fontSizeDisplay,
            '--font-size-h1': LAYOUT_TOKENS.fontSizeH1,
            '--font-size-h2': LAYOUT_TOKENS.fontSizeH2,
            '--font-size-h3': LAYOUT_TOKENS.fontSizeH3,
            '--font-size-h4': LAYOUT_TOKENS.fontSizeH4,
            '--font-size-body-lg': LAYOUT_TOKENS.fontSizeBodyLg,
            '--font-size-body': LAYOUT_TOKENS.fontSizeBody,
            '--font-size-body-sm': LAYOUT_TOKENS.fontSizeBodySm,
            '--font-size-caption': LAYOUT_TOKENS.fontSizeCaption,
            '--font-size-overline': LAYOUT_TOKENS.fontSizeOverline,
            '--font-size-label': LAYOUT_TOKENS.fontSizeLabel,
            '--line-height-tight': String(LAYOUT_TOKENS.lineHeightTight),
            '--line-height-snug': String(LAYOUT_TOKENS.lineHeightSnug),
            '--line-height-normal': String(LAYOUT_TOKENS.lineHeightNormal),
            '--line-height-relaxed': String(LAYOUT_TOKENS.lineHeightRelaxed),
            '--line-height-loose': String(LAYOUT_TOKENS.lineHeightLoose),
            ...Object.fromEntries(
              THEME_BRAND_KEYS.map((b) => [`--brand-${b}`, BRAND_COLORS[b]]),
            ),
          },
          body: {
            backgroundColor: 'var(--background)',
            backgroundImage: reducedAtmosphere
              ? 'linear-gradient(180deg, color-mix(in srgb, var(--surface) 45%, var(--background)) 0%, var(--background) 100%)'
              : [
                  'radial-gradient(circle at 12% 0%, color-mix(in srgb, var(--primary) 14%, transparent) 0%, transparent 36%)',
                  'radial-gradient(circle at 86% 8%, color-mix(in srgb, var(--accent) 12%, transparent) 0%, transparent 30%)',
                  'radial-gradient(circle at 55% 92%, color-mix(in srgb, var(--primary) 6%, transparent) 0%, transparent 24%)',
                  'linear-gradient(180deg, color-mix(in srgb, var(--surface) 52%, var(--background)) 0%, var(--background) 42%, color-mix(in srgb, var(--background) 98%, var(--foreground)) 100%)',
                ].join(', '),
            backgroundAttachment: 'fixed',
            color: 'var(--foreground)',
            WebkitFontSmoothing: 'antialiased',
            MozOsxFontSmoothing: 'grayscale',
            textRendering: 'geometricPrecision',
            cursor: 'default',
          },
          '*:focus-visible': {
            outline: `2px solid color-mix(in srgb, var(--primary) 62%, transparent)`,
            outlineOffset: LAYOUT_TOKENS.focusRingOffset,
          },
        },
      },
      MuiTextField: {
        defaultProps: {
          size: 'medium',
        },
      },
      MuiFormControl: {
        defaultProps: {
          size: 'medium',
        },
      },
      MuiDrawer: {
        styleOverrides: {
          paper: {
            transition:
              'transform 280ms var(--ease-emphasized), box-shadow var(--transition-duration) ease, border-color var(--transition-duration) ease',
          },
        },
      },
      MuiButton: {
        defaultProps: { disableElevation: true, disableRipple: true },
        styleOverrides: {
          root: {
            textTransform: 'none',
            fontWeight: 600,
            borderRadius: R,
            boxShadow: 'none',
            minHeight: LAYOUT_TOKENS.buttonMinHeight,
            transition:
              'color var(--transition-duration) ease, background-color var(--transition-duration) ease, border-color var(--transition-duration) ease, box-shadow var(--transition-duration) var(--ease-emphasized), transform var(--transition-duration) var(--ease-emphasized), background-image var(--transition-duration) ease',
          },
          contained: {
            backgroundColor: 'var(--primary)',
            color: 'var(--primary-fg)',
            border: 'none',
            borderTop: '1px solid color-mix(in srgb, var(--primary-fg) 8%, transparent)',
            '&:hover': {
              backgroundColor: 'color-mix(in srgb, var(--primary) 96%, white)',
            },
            '&:active': {
              backgroundColor: 'color-mix(in srgb, var(--primary) 90%, white)',
              borderTopColor: 'transparent',
            },
          },
          /**
           * 主色拟物填充：主题层一次生效（`os3dLanguage` 阴影栈 + 轻体积渐变）。
           * 仅 `color=primary` 的 contained 挂载，避免与 secondary 等混用。
           */
          containedPrimary: {
            boxShadow: 'var(--os3d-primary-button-stack)',
            backgroundImage:
              'linear-gradient(180deg, color-mix(in srgb, var(--primary-fg) 14%, transparent) 0%, color-mix(in srgb, var(--primary-fg) 4%, transparent) 54%, transparent 92%)',
            '&:hover': {
              boxShadow: 'var(--os3d-primary-button-stack-hover)',
              transform: 'translateY(-0.5px)',
            },
            '&:active': {
              boxShadow: 'var(--os3d-primary-button-stack-active)',
              transform: 'translateY(0.15px)',
            },
            '&.Mui-disabled': {
              boxShadow: 'none',
              transform: 'none',
              backgroundImage: 'none',
            },
          },
          /** 否则 contained 会盖住 MUI 的 color=error，确认类危险操作无法显示红色 */
          containedError: {
            backgroundColor: 'var(--semantic-danger)',
            color: 'var(--primary-fg)',
            borderTop: '1px solid color-mix(in srgb, var(--primary-fg) 8%, transparent)',
            boxShadow: 'var(--os3d-danger-button-stack)',
            backgroundImage:
              'linear-gradient(180deg, color-mix(in srgb, var(--primary-fg) 12%, transparent) 0%, color-mix(in srgb, var(--primary-fg) 4%, transparent) 54%, transparent 88%)',
            '&:hover': {
              backgroundColor: 'color-mix(in srgb, var(--semantic-danger) 92%, black)',
              boxShadow: 'var(--os3d-danger-button-stack-hover)',
              transform: 'translateY(-0.25px)',
            },
            '&:active': {
              backgroundColor: 'color-mix(in srgb, var(--semantic-danger) 86%, black)',
              borderTopColor: 'transparent',
              boxShadow: 'var(--os3d-danger-button-stack-active)',
              transform: 'translateY(0.15px)',
            },
            '&.Mui-disabled': {
              boxShadow: 'none',
              transform: 'none',
              backgroundImage: 'none',
            },
          },
          outlined: {
            backgroundColor: 'var(--input-surface)',
            backgroundImage: 'none',
            borderColor: 'var(--outlined-border-rest)',
            boxShadow: '0 1px 2px rgba(148, 163, 184, 0.08)',
            '&:hover': {
              borderColor: 'var(--outlined-border-hover)',
              backgroundColor: 'var(--card)',
              transform: 'translateY(-0.5px)',
            },
            '&:active': { transform: 'translateY(0)' },
          },
          text: {
            color: 'var(--muted)',
            '&:hover': {
              backgroundColor: 'color-mix(in srgb, var(--primary) 6%, transparent)',
              color: 'var(--primary)',
            },
          },
          sizeLarge: {
            minHeight: LAYOUT_TOKENS.buttonMinHeightLarge,
            fontSize: '1rem',
            paddingLeft: LAYOUT_TOKENS.buttonPaddingXLarge,
            paddingRight: LAYOUT_TOKENS.buttonPaddingXLarge,
          },
          sizeSmall: {
            minHeight: LAYOUT_TOKENS.buttonMinHeightSmall,
            fontSize: 'var(--font-size-caption)',
          },
        },
      },
      MuiAppBar: {
        styleOverrides: {
          root: {
            boxShadow: 'none',
            borderBottom: '1px solid var(--border-subtle)',
            backdropFilter: 'blur(var(--glass-blur))',
            WebkitBackdropFilter: 'blur(var(--glass-blur))',
            backgroundColor: 'var(--app-bar-glass)',
            transition: 'background-color var(--transition-duration) ease, border-color var(--transition-duration) ease',
          },
        },
      },
      MuiPaper: {
        styleOverrides: {
          root: {
            boxShadow: 'none',
            border: 'none',
            backgroundImage:
              'linear-gradient(180deg, color-mix(in srgb, #fff 12%, transparent) 0%, color-mix(in srgb, #fff 4%, transparent) 42%, transparent 92%)',
          },
        },
      },
      MuiCard: {
        styleOverrides: {
          root: {
            borderRadius: R_CARD,
            border: '1px solid var(--card-glass-border)',
            boxShadow: 'var(--card-glass-shadow)',
            backgroundColor: 'var(--card-glass)',
            backdropFilter: 'blur(28px) saturate(1.4)',
            WebkitBackdropFilter: 'blur(28px) saturate(1.4)',
          },
        },
      },
      MuiTabs: {
        styleOverrides: {
          root: {
            backgroundColor: 'var(--card)',
            borderBottom: '1px solid var(--form-outline-rest)',
          },
          indicator: {
            height: 'var(--accent-line-height)',
          },
        },
      },
      MuiTab: {
        styleOverrides: {
          root: {
            textTransform: 'none',
            fontWeight: 600,
            fontSize: 'var(--font-size-body)',
            minHeight: 48,
            color: 'var(--muted)',
            '&.Mui-selected': {
              color: 'var(--primary)',
            },
          },
        },
      },
      MuiCardContent: {
        styleOverrides: {
          root: {
            padding: LAYOUT_TOKENS.cardContentPadding,
            '&:last-child': { paddingBottom: LAYOUT_TOKENS.cardContentPadding },
          },
        },
      },
      MuiInputLabel: {
        defaultProps: {
          shrink: true,
        },
        styleOverrides: {
          root: {
            position: 'static',
            transform: 'none',
            marginBottom: '6px',
            maxWidth: '100%',
            pointerEvents: 'auto',
            fontSize: 'var(--font-size-caption)',
            fontWeight: 600,
            lineHeight: 1.3,
            letterSpacing: '0.01em',
            color: 'var(--text-secondary)',
            '&.Mui-focused': {
              color: 'var(--primary)',
            },
            '&.Mui-disabled': {
              color: 'var(--text-tertiary)',
              opacity: 1,
            },
          },
        },
      },
      MuiFormHelperText: {
        styleOverrides: {
          root: {
            marginLeft: 2,
            marginRight: 0,
            marginTop: 5,
            fontSize: '0.78rem',
            lineHeight: 1.4,
            color: 'var(--text-tertiary)',
          },
        },
      },
      MuiOutlinedInput: {
        defaultProps: {
          notched: false,
        },
        styleOverrides: {
          root: {
            borderRadius: R,
            minHeight: LAYOUT_TOKENS.formControlHeight,
            backgroundColor: 'var(--input-surface)',
            backgroundImage: 'none',
            boxShadow:
              mode === 'light'
                ? '0 1px 2px rgba(148, 163, 184, 0.08), inset 0 1px 0 rgba(255, 255, 255, 0.95)'
                : 'inset 0 1px 2px rgba(0, 0, 0, 0.22)',
            transition:
              'background-color var(--transition-duration) ease, box-shadow var(--transition-duration) var(--ease-out-smooth)',
            '&.MuiInputBase-sizeSmall': {
              minHeight: 34,
            },
            '&.MuiInputBase-multiline': {
              minHeight: 'auto',
              padding: '8px 12px',
            },
            '& .MuiOutlinedInput-input': {
              padding: '8.5px 12px',
              fontSize: 'var(--font-size-body-sm)',
            },
            '& .MuiOutlinedInput-inputSizeSmall': {
              padding: '5.5px 10px',
            },
            '& .MuiInputBase-inputMultiline': {
              padding: 0,
            },
            '& legend': {
              display: 'none',
            },
            '& .MuiOutlinedInput-notchedOutline': {
              top: 0,
              borderColor: 'var(--outlined-border-rest)',
              transition:
                'border-color var(--transition-duration-emphasized) var(--ease-emphasized), border-width var(--transition-duration) ease',
            },
            '& .MuiInputBase-input::placeholder': {
              opacity: 0.72,
              color: 'var(--muted)',
            },
            '&:hover .MuiOutlinedInput-notchedOutline': {
              borderColor: 'var(--outlined-border-hover)',
            },
            '&.Mui-focused': {
              backgroundColor: 'var(--card)',
              boxShadow: '0 0 0 3px color-mix(in srgb, var(--primary) 14%, transparent)',
              '& .MuiOutlinedInput-notchedOutline': {
                borderColor: 'color-mix(in srgb, var(--primary) 64%, var(--border))',
                borderWidth: 1,
              },
            },
            '&.Mui-disabled': {
              opacity: 1,
              backgroundColor:
                mode === 'light'
                  ? 'rgba(244, 247, 252, 0.8)'
                  : 'rgba(15, 23, 42, 0.25)',
              boxShadow: 'none',
              '& .MuiOutlinedInput-notchedOutline': {
                borderColor:
                  'color-mix(in srgb, var(--border) 32%, transparent)',
              },
              '& .MuiInputBase-input': {
                color: 'var(--text-tertiary)',
                WebkitTextFillColor: 'var(--text-tertiary)',
                opacity: 1,
              },
            },
          },
        },
      },
      MuiChip: {
        styleOverrides: {
          root: {
            borderRadius: R_CHIP,
            fontWeight: 600,
            fontSize: 'var(--font-size-caption)',
            transition: 'background-color var(--transition-duration) ease, border-color var(--transition-duration) ease, color var(--transition-duration) ease',
          },
          outlined: {
            backgroundColor: 'color-mix(in srgb, var(--card) 64%, var(--surface))',
            borderColor: 'color-mix(in srgb, var(--border) 14%, transparent)',
            boxShadow: 'var(--os3d-control-soft-lift-stack)',
            '&:hover': {
              backgroundColor: 'color-mix(in srgb, var(--primary) 2.5%, var(--card))',
              borderColor: 'color-mix(in srgb, var(--border) 20%, transparent)',
              color: 'var(--primary)',
            },
          },
        },
      },
      MuiIconButton: {
        defaultProps: { disableRipple: true },
        styleOverrides: {
          root: {
            borderRadius: R_CHIP,
            transition: 'color var(--transition-duration) ease, background-color var(--transition-duration) ease, transform var(--transition-duration) ease',
            '&:hover': {
              backgroundColor: 'color-mix(in srgb, var(--primary) 6%, transparent)',
              color: 'var(--primary)',
            },
            '&:active': { transform: 'translateY(1px)' },
            '&:focus-visible': {
              outline: 'var(--focus-ring-width) solid var(--primary)',
              outlineOffset: 'var(--focus-ring-offset)',
            },
            '@media (prefers-reduced-motion: reduce)': {
              '&:active': { transform: 'none' },
            },
          },
        },
      },
      MuiDivider: {
        styleOverrides: {
          root: {
            borderColor: 'color-mix(in srgb, var(--border) 20%, transparent)',
          },
        },
      },
      /**
       * 开关：井底轨道 + 内凹阴影；滑块顶高光模拟 3D，选中轨与拇指同主色系。
       * Switch — inset track well, glossy thumb; checked state aligns with primary.
       */
      MuiSwitch: {
        defaultProps: { disableRipple: true },
        styleOverrides: {
          root: {
            width: 42,
            height: 24,
            padding: 0,
            overflow: 'visible',
            display: 'inline-flex',
            flexShrink: 0,
          },
          sizeSmall: {
            width: 34,
            height: 20,
            padding: 0,
            '& .MuiSwitch-switchBase': {
              padding: 3,
              '&.Mui-checked': {
                transform: 'translateX(14px)',
              },
            },
            '& .MuiSwitch-thumb': {
              width: 14,
              height: 14,
            },
          },
          switchBase: {
            padding: 3,
            color: '#ffffff',
            transitionDuration: '180ms',
            '&:hover': {
              backgroundColor: 'transparent',
            },
            '& .MuiSwitch-input': {
              left: 0,
              width: '100%',
              height: '100%',
            },
            '&.Mui-checked': {
              transform: 'translateX(18px)',
              color: '#ffffff',
              '&:hover': {
                backgroundColor: 'transparent',
              },
              '& + .MuiSwitch-track': {
                backgroundColor: 'var(--primary)',
                opacity: 1,
                border: 'none',
              },
            },
            '&.Mui-focusVisible .MuiSwitch-thumb': {
              boxShadow: '0 0 0 3px color-mix(in srgb, var(--primary) 32%, transparent)',
            },
            '&.Mui-disabled + .MuiSwitch-track': {
              opacity: 0.45,
            },
          },
          thumb: {
            width: 18,
            height: 18,
            borderRadius: '50%',
            backgroundColor: '#ffffff',
            boxShadow: '0 1px 3px rgba(15, 23, 42, 0.22), 0 0 0 0.5px rgba(15, 23, 42, 0.06)',
          },
          track: {
            borderRadius: 999,
            opacity: 1,
            border: 'none',
            backgroundColor:
              mode === 'light'
                ? 'rgba(120, 130, 148, 0.28)'
                : 'rgba(148, 163, 184, 0.30)',
            boxShadow: 'inset 0 1px 2px rgba(15, 23, 42, 0.08)',
            transition: 'background-color 180ms ease',
          },
        },
      },
      /**
       * MUI 默认 `marginLeft:-11`（与 labelPlacement start 时 `marginRight:-11`）用于与 TextField 标签对齐，
       * 会把 Switch/Checkbox 拉出卡片内容区，在 `overflow:auto` 的 Section 里裁切滑块描边。
       * Remove negative margins; use flex gap for control/label spacing.
       */
      MuiFormControlLabel: {
        styleOverrides: {
          root: {
            marginLeft: 0,
            marginRight: 16,
            columnGap: 8,
            '&.MuiFormControlLabel-labelPlacementStart': {
              marginRight: 0,
              marginLeft: 16,
              columnGap: 8,
            },
            '&.MuiFormControlLabel-labelPlacementTop, &.MuiFormControlLabel-labelPlacementBottom':
              {
                marginLeft: 16,
              },
          },
        },
      },
      /** 矢量井字 + 对勾，与 `--input-idle-well` 一致 */
      MuiCheckbox: {
        defaultProps: {
          disableRipple: true,
          color: 'primary',
          icon: createElement(OsCheckboxIcon),
          checkedIcon: createElement(OsCheckboxCheckedIcon),
          indeterminateIcon: createElement(OsCheckboxIndeterminateIcon),
        },
        styleOverrides: {
          root: {
            padding: 8,
            color: 'var(--muted)',
            borderRadius: R,
            transition:
              'background-color var(--transition-duration) ease, box-shadow var(--transition-duration) ease',
            '&:hover': {
              backgroundColor:
                'color-mix(in srgb, var(--primary) 5%, transparent)',
            },
            '&.Mui-focusVisible': {
              outline: 'var(--focus-ring-width) solid var(--primary)',
              outlineOffset: 'var(--focus-ring-offset)',
            },
            '&.Mui-checked, &.MuiCheckbox-indeterminate': {
              color: 'var(--primary)',
            },
            '&.Mui-disabled': {
              opacity: 0.42,
            },
          },
        },
      },
      MuiRadio: {
        defaultProps: {
          disableRipple: true,
          color: 'primary',
          icon: createElement(OsRadioIcon),
          checkedIcon: createElement(OsRadioCheckedIcon),
        },
        styleOverrides: {
          root: {
            padding: 8,
            borderRadius: '50%',
            color: 'var(--muted)',
            '&:hover': {
              backgroundColor:
                'color-mix(in srgb, var(--primary) 5%, transparent)',
            },
            '&.Mui-focusVisible': {
              outline: 'var(--focus-ring-width) solid var(--primary)',
              outlineOffset: 'var(--focus-ring-offset)',
            },
            '&.Mui-checked': { color: 'var(--primary)' },
            '&.Mui-disabled': { opacity: 0.42 },
          },
        },
      },
      /** Select / 右键菜单等：毛玻璃浮层 */
      MuiMenu: {
        styleOverrides: {
          paper: {
            marginTop: 1,
            borderRadius: R_CARD,
            border: '1px solid var(--card-glass-border)',
            boxShadow: 'var(--card-glass-shadow)',
            backgroundColor: 'var(--card-glass)',
            backgroundImage:
              'linear-gradient(135deg, color-mix(in srgb, #fff 14%, transparent) 0%, transparent 55%)',
            backdropFilter: 'blur(40px) saturate(1.7)',
            WebkitBackdropFilter: 'blur(40px) saturate(1.7)',
            paddingTop: 8,
            paddingBottom: 8,
          },
        },
      },
      MuiPopover: {
        styleOverrides: {
          paper: {
            borderRadius: R_CARD,
            border: '1px solid var(--card-glass-border)',
            boxShadow: 'var(--card-glass-shadow)',
            backgroundColor: 'var(--card-glass)',
            backgroundImage:
              'linear-gradient(135deg, color-mix(in srgb, #fff 12%, transparent) 0%, transparent 52%)',
            backdropFilter: 'blur(40px) saturate(1.7)',
            WebkitBackdropFilter: 'blur(40px) saturate(1.7)',
          },
        },
      },
      MuiDialog: {
        styleOverrides: {
          backdrop: {
            backgroundColor: 'var(--backdrop-overlay)',
            backdropFilter: 'blur(6px)',
            WebkitBackdropFilter: 'blur(6px)',
          },
          paper: {
            borderRadius: R_CARD,
            border: '1px solid var(--card-glass-border)',
            boxShadow: 'var(--card-glass-shadow)',
            backgroundColor: 'var(--dialog-glass)',
            backgroundImage:
              'linear-gradient(135deg, color-mix(in srgb, #fff 12%, transparent) 0%, transparent 55%)',
            backdropFilter: 'blur(36px) saturate(1.5)',
            WebkitBackdropFilter: 'blur(36px) saturate(1.5)',
          },
        },
      },
      /**
       * 配置侧栏、设置式子导航等与系统设置列表一致：无 ripple、选中用主色浅底。
       * Settings-style nav rows (ConfigSubNavLayout); keep layout-only sx in the caller.
       */
      MuiListItemButton: {
        defaultProps: { disableRipple: true },
        styleOverrides: {
          root: {
            borderRadius: R,
            color: 'var(--foreground)',
            transition:
              'background-color var(--transition-duration) ease, color var(--transition-duration) ease',
            '&:hover': {
              backgroundColor: 'color-mix(in srgb, var(--foreground) 4%, transparent)',
            },
            '&:focus-visible': {
              outline: 'var(--focus-ring-width) solid var(--primary)',
              outlineOffset: 2,
            },
            '&.Mui-selected': {
              backgroundColor: 'color-mix(in srgb, var(--primary) 10%, transparent)',
              color: 'var(--primary)',
              '&:hover': {
                backgroundColor: 'color-mix(in srgb, var(--primary) 14%, transparent)',
              },
            },
          },
        },
      },
      /** Toast（Snackbar）语义色仍由 ToastProvider 注入，结构与字体由主题统一 */
      MuiSnackbarContent: {
        styleOverrides: {
          root: {
            borderRadius: R,
            fontWeight: 600,
            fontSize: 'var(--font-size-body-sm)',
            boxShadow: 'none',
            border: '1px solid',
            borderColor: 'transparent',
          },
        },
      },
      MuiSlider: {
        styleOverrides: {
          root: {
            color: 'var(--primary)',
            height: 4,
          },
          rail: {
            opacity: 1,
            borderRadius: 1,
            backgroundColor: 'color-mix(in srgb, var(--foreground) 9%, transparent)',
          },
          track: {
            border: 'none',
            borderRadius: 1,
          },
          thumb: {
            width: 18,
            height: 18,
            borderRadius: R,
            backgroundColor: 'var(--card)',
            border: '2px solid var(--primary)',
            '&:hover, &.Mui-focusVisible': {
              boxShadow: '0 0 0 6px color-mix(in srgb, var(--primary) 22%, transparent)',
            },
          },
        },
      },
      MuiTooltip: {
        defaultProps: { arrow: true },
        styleOverrides: {
          tooltip: {
            backgroundColor:
              mode === 'light'
                ? 'rgba(30, 35, 48, 0.90)'
                : 'rgba(20, 26, 36, 0.94)',
            color: '#f8fafc',
            border: '1px solid rgba(255, 255, 255, 0.12)',
            backdropFilter: 'blur(12px)',
            WebkitBackdropFilter: 'blur(12px)',
            fontSize: '0.78rem',
            fontWeight: 500,
            borderRadius: 'calc(var(--radius-chip) - 2px)',
            padding: '5px 10px',
            boxShadow: '0 8px 20px -8px rgba(0, 0, 0, 0.35)',
          },
          arrow: {
            color:
              mode === 'light'
                ? 'rgba(30, 35, 48, 0.90)'
                : 'rgba(20, 26, 36, 0.94)',
          },
        },
      },
      MuiToggleButtonGroup: {
        styleOverrides: {
          root: {
            display: 'inline-flex',
            flexWrap: 'nowrap',
            overflowX: 'auto',
            maxWidth: '100%',
            scrollbarWidth: 'none',
            '&::-webkit-scrollbar': {
              display: 'none',
            },
            padding: 4,
            gap: 4,
            minHeight: 36,
            borderRadius: '11px',
            backgroundColor: 'var(--input-idle-well)',
            backgroundImage: 'none',
            boxShadow: 'none',
            alignItems: 'center',
            '&.MuiToggleButtonGroup-fullWidth': {
              display: 'flex',
              width: '100%',
              '& .MuiToggleButtonGroup-grouped': {
                flex: 1,
              },
            },
          },
          grouped: {
            flex: '0 0 auto',
            whiteSpace: 'nowrap',
            border: 'none !important',
            borderRadius: '8px !important',
            textTransform: 'none',
            fontWeight: 600,
            fontSize: '0.8125rem',
            minHeight: 28,
            paddingTop: 0,
            paddingBottom: 0,
            paddingLeft: 14,
            paddingRight: 14,
            alignItems: 'center',
            justifyContent: 'center',
            lineHeight: 1,
            transition:
              'background-color 150ms ease, color 150ms ease, box-shadow 150ms ease',
            backgroundColor: 'transparent',
            color: 'var(--text-secondary)',
            boxShadow: 'none',
            '&.Mui-selected': {
              backgroundColor: 'var(--card)',
              color: 'var(--primary)',
              boxShadow: '0 2px 6px rgba(15, 23, 42, 0.08), 0 1px 2px rgba(15, 23, 42, 0.04)',
              position: 'relative',
              zIndex: 1,
              '&:hover': {
                backgroundColor: 'var(--card)',
              },
            },
            '&:hover': {
              backgroundColor: 'color-mix(in srgb, var(--foreground) 4%, transparent)',
              color: 'var(--text-primary)',
            },
          },
        },
      },
      MuiLink: {
        styleOverrides: {
          root: {
            color: 'var(--primary)',
            fontWeight: 600,
            textDecoration: 'none',
            transition: 'color var(--transition-duration) ease',
            '&:hover': {
              color: 'color-mix(in srgb, var(--primary) 78%, var(--foreground))',
              textDecoration: 'none',
            },
          },
        },
      },
    },
  })
}
