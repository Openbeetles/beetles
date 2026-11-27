import { useCallback, useEffect, useMemo, useState, type PropsWithChildren } from 'react'
import type { ThemeBrand, ThemeMode } from '../config/themeTokens'
import {
  AppPreferencesContext,
  defaultPreferences,
  isDockMode,
  isDockPosition,
  isDockSize,
  isLanguage,
  isOsDesktopPreset,
  isThemeSetting,
  type AppPreferencesState,
  type DockMode,
  type DockPosition,
  type DockSize,
  type OsDesktopPreset,
  type ThemeSetting,
} from './appPreferencesContext'
import { resolveLanguageFromBrowser } from '../i18n/language'

const STORAGE_KEY = 'beetle-os.shell.preferences.v1'
const LEGACY_STORAGE_KEY = 'ai-job-market.app.preferences.v1'

function isThemeMode(value: unknown): value is ThemeMode {
  return value === 'light' || value === 'dark'
}

function isThemeBrand(value: unknown): value is ThemeBrand {
  return value === 'blue' || value === 'teal' || value === 'logo' || value === 'firmware'
}

function detectSystemThemeMode(): ThemeMode {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
    return 'light'
  }
  return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
}

function loadPreferences(): AppPreferencesState {
  const browserLanguage = resolveLanguageFromBrowser(defaultPreferences.language)
  try {
    const raw =
      localStorage.getItem(STORAGE_KEY) ?? localStorage.getItem(LEGACY_STORAGE_KEY)
    if (!raw) {
      return { ...defaultPreferences, language: browserLanguage }
    }
    const parsed: unknown = JSON.parse(raw)
    if (!parsed || typeof parsed !== 'object') {
      return { ...defaultPreferences, language: browserLanguage }
    }
    const r = parsed as Record<string, unknown>
    const resolvedThemeSetting: ThemeSetting = isThemeSetting(r.themeSetting)
      ? r.themeSetting
      : isThemeMode(r.themeMode)
        ? r.themeMode
        : defaultPreferences.themeSetting

    return {
      language: isLanguage(r.language) ? r.language : browserLanguage,
      osPreset: isOsDesktopPreset(r.osPreset) ? r.osPreset : defaultPreferences.osPreset,
      themeSetting: resolvedThemeSetting,
      themeBrand: isThemeBrand(r.themeBrand) ? r.themeBrand : defaultPreferences.themeBrand,
      dockPosition: isDockPosition(r.dockPosition) ? r.dockPosition : defaultPreferences.dockPosition,
      dockMode: isDockMode(r.dockMode) ? r.dockMode : defaultPreferences.dockMode,
      dockSize: isDockSize(r.dockSize) ? r.dockSize : defaultPreferences.dockSize,
      dockAutoHide: typeof r.dockAutoHide === 'boolean' ? r.dockAutoHide : defaultPreferences.dockAutoHide,
      dockMagnification:
        typeof r.dockMagnification === 'boolean' ? r.dockMagnification : defaultPreferences.dockMagnification,
      statusBarShowTelemetry:
        typeof r.statusBarShowTelemetry === 'boolean'
          ? r.statusBarShowTelemetry
          : defaultPreferences.statusBarShowTelemetry,
      statusBarShowSeconds:
        typeof r.statusBarShowSeconds === 'boolean'
          ? r.statusBarShowSeconds
          : defaultPreferences.statusBarShowSeconds,
      desktopShowWidgets:
        typeof r.desktopShowWidgets === 'boolean'
          ? r.desktopShowWidgets
          : defaultPreferences.desktopShowWidgets,
      desktopShowSpotlight:
        typeof r.desktopShowSpotlight === 'boolean'
          ? r.desktopShowSpotlight
          : defaultPreferences.desktopShowSpotlight,
      reducedAtmosphere:
        typeof r.reducedAtmosphere === 'boolean' ? r.reducedAtmosphere : defaultPreferences.reducedAtmosphere,
    }
  } catch {
    return { ...defaultPreferences, language: browserLanguage }
  }
}

export function AppPreferencesProvider({ children }: PropsWithChildren) {
  const [state, setState] = useState<AppPreferencesState>(loadPreferences)
  const [systemMode, setSystemMode] = useState<ThemeMode>(detectSystemThemeMode)

  useEffect(() => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(state))
  }, [state])

  useEffect(() => {
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return
    const mq = window.matchMedia('(prefers-color-scheme: dark)')
    const onChange = (event: MediaQueryListEvent) => {
      setSystemMode(event.matches ? 'dark' : 'light')
    }
    mq.addEventListener('change', onChange)
    return () => mq.removeEventListener('change', onChange)
  }, [])

  const themeMode: ThemeMode = state.themeSetting === 'system' ? systemMode : state.themeSetting

  const setLanguage = useCallback((language: AppPreferencesState['language']) => {
    setState((prev) => ({ ...prev, language }))
  }, [])
  const applyOsPreset = useCallback((osPreset: OsDesktopPreset) => {
    setState((prev) => {
      switch (osPreset) {
        case 'windows':
          return {
            ...prev,
            osPreset,
            themeBrand: 'blue',
            dockPosition: 'bottom',
            dockMode: 'docked',
            dockMagnification: false,
          }
        case 'macos':
          return {
            ...prev,
            osPreset,
            themeBrand: 'blue',
            dockPosition: 'bottom',
            dockMode: 'floating',
            dockMagnification: true,
          }
        case 'ubuntu':
          return {
            ...prev,
            osPreset,
            themeBrand: 'firmware',
            dockPosition: 'left',
            dockMode: 'docked',
            dockMagnification: false,
          }
        case 'beetle':
        default:
          return {
            ...prev,
            osPreset: 'beetle',
            themeBrand: 'logo',
            dockPosition: 'bottom',
            dockMode: 'floating',
            dockMagnification: true,
          }
      }
    })
  }, [])
  const setThemeSetting = useCallback((themeSetting: ThemeSetting) => {
    setState((prev) => ({ ...prev, themeSetting }))
  }, [])
  const setThemeMode = useCallback((mode: ThemeMode) => {
    setState((prev) => ({ ...prev, themeSetting: mode }))
  }, [])
  const setThemeBrand = useCallback((themeBrand: ThemeBrand) => {
    setState((prev) => ({ ...prev, themeBrand }))
  }, [])
  const setDockPosition = useCallback((dockPosition: DockPosition) => {
    setState((prev) => ({ ...prev, dockPosition }))
  }, [])
  const setDockMode = useCallback((dockMode: DockMode) => {
    setState((prev) => ({ ...prev, dockMode }))
  }, [])
  const setDockSize = useCallback((dockSize: DockSize) => {
    setState((prev) => ({ ...prev, dockSize }))
  }, [])
  const setDockAutoHide = useCallback((dockAutoHide: boolean) => {
    setState((prev) => ({ ...prev, dockAutoHide }))
  }, [])
  const setDockMagnification = useCallback((dockMagnification: boolean) => {
    setState((prev) => ({ ...prev, dockMagnification }))
  }, [])
  const setStatusBarShowTelemetry = useCallback((statusBarShowTelemetry: boolean) => {
    setState((prev) => ({ ...prev, statusBarShowTelemetry }))
  }, [])
  const setStatusBarShowSeconds = useCallback((statusBarShowSeconds: boolean) => {
    setState((prev) => ({ ...prev, statusBarShowSeconds }))
  }, [])
  const setDesktopShowWidgets = useCallback((desktopShowWidgets: boolean) => {
    setState((prev) => ({ ...prev, desktopShowWidgets }))
  }, [])
  const setDesktopShowSpotlight = useCallback((desktopShowSpotlight: boolean) => {
    setState((prev) => ({ ...prev, desktopShowSpotlight }))
  }, [])
  const setReducedAtmosphere = useCallback((reducedAtmosphere: boolean) => {
    setState((prev) => ({ ...prev, reducedAtmosphere }))
  }, [])
  const resetShellPreferences = useCallback(() => {
    setState((prev) => ({ ...defaultPreferences, language: prev.language }))
  }, [])

  const value = useMemo(
    () => ({
      ...state,
      themeMode,
      setLanguage,
      applyOsPreset,
      setThemeSetting,
      setThemeMode,
      setThemeBrand,
      setDockPosition,
      setDockMode,
      setDockSize,
      setDockAutoHide,
      setDockMagnification,
      setStatusBarShowTelemetry,
      setStatusBarShowSeconds,
      setDesktopShowWidgets,
      setDesktopShowSpotlight,
      setReducedAtmosphere,
      resetShellPreferences,
    }),
    [
      state,
      themeMode,
      setLanguage,
      applyOsPreset,
      setThemeSetting,
      setThemeMode,
      setThemeBrand,
      setDockPosition,
      setDockMode,
      setDockSize,
      setDockAutoHide,
      setDockMagnification,
      setStatusBarShowTelemetry,
      setStatusBarShowSeconds,
      setDesktopShowWidgets,
      setDesktopShowSpotlight,
      setReducedAtmosphere,
      resetShellPreferences,
    ],
  )

  return <AppPreferencesContext.Provider value={value}>{children}</AppPreferencesContext.Provider>
}
