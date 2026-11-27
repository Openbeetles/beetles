import { createContext } from 'react'
import type { ThemeBrand, ThemeMode } from '../config/themeTokens'

export type AppLanguage = 'zh-CN' | 'en-US'
export type ThemeSetting = ThemeMode | 'system'
export type OsDesktopPreset = 'beetle' | 'windows' | 'macos' | 'ubuntu'
export type DockPosition = 'bottom' | 'left' | 'right'
export type DockMode = 'floating' | 'docked'
export type DockSize = 'compact' | 'standard' | 'large'

export function isLanguage(value: unknown): value is AppLanguage {
  return value === 'zh-CN' || value === 'en-US'
}

export function isOsDesktopPreset(value: unknown): value is OsDesktopPreset {
  return value === 'beetle' || value === 'windows' || value === 'macos' || value === 'ubuntu'
}

export function isThemeSetting(value: unknown): value is ThemeSetting {
  return value === 'light' || value === 'dark' || value === 'system'
}

export function isDockPosition(value: unknown): value is DockPosition {
  return value === 'bottom' || value === 'left' || value === 'right'
}

export function isDockMode(value: unknown): value is DockMode {
  return value === 'floating' || value === 'docked'
}

export function isDockSize(value: unknown): value is DockSize {
  return value === 'compact' || value === 'standard' || value === 'large'
}

export interface AppPreferencesState {
  language: AppLanguage
  osPreset: OsDesktopPreset
  themeSetting: ThemeSetting
  themeBrand: ThemeBrand
  dockPosition: DockPosition
  dockMode: DockMode
  dockSize: DockSize
  dockAutoHide: boolean
  dockMagnification: boolean
  statusBarShowTelemetry: boolean
  statusBarShowSeconds: boolean
  desktopShowWidgets: boolean
  desktopShowSpotlight: boolean
  reducedAtmosphere: boolean
}

export interface AppPreferencesContextValue extends AppPreferencesState {
  /** 解析 system 媒体查询后的实际明暗模式 */
  themeMode: ThemeMode
  setLanguage: (language: AppLanguage) => void
  applyOsPreset: (preset: OsDesktopPreset) => void
  setThemeSetting: (setting: ThemeSetting) => void
  setThemeMode: (mode: ThemeMode) => void
  setThemeBrand: (brand: ThemeBrand) => void
  setDockPosition: (position: DockPosition) => void
  setDockMode: (mode: DockMode) => void
  setDockSize: (size: DockSize) => void
  setDockAutoHide: (enabled: boolean) => void
  setDockMagnification: (enabled: boolean) => void
  setStatusBarShowTelemetry: (enabled: boolean) => void
  setStatusBarShowSeconds: (enabled: boolean) => void
  setDesktopShowWidgets: (enabled: boolean) => void
  setDesktopShowSpotlight: (enabled: boolean) => void
  setReducedAtmosphere: (enabled: boolean) => void
  resetShellPreferences: () => void
}

export const defaultPreferences: AppPreferencesState = {
  language: 'zh-CN',
  osPreset: 'beetle',
  themeSetting: 'light',
  themeBrand: 'logo',
  dockPosition: 'bottom',
  dockMode: 'floating',
  dockSize: 'standard',
  dockAutoHide: false,
  dockMagnification: true,
  statusBarShowTelemetry: true,
  statusBarShowSeconds: false,
  desktopShowWidgets: true,
  desktopShowSpotlight: true,
  reducedAtmosphere: false,
}

export const AppPreferencesContext = createContext<AppPreferencesContextValue | null>(null)
