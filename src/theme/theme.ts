export type ThemeMode = 'custom' | 'light' | 'dark'

export type ResolvedTheme = 'light' | 'dark'

export const THEME_MODES: ThemeMode[] = ['custom', 'light', 'dark']

export function isThemeMode(value: string): value is ThemeMode {
  return THEME_MODES.includes(value as ThemeMode)
}
