import { computed, ref } from 'vue'
import { isThemeMode, type ResolvedTheme, type ThemeMode } from '@/theme/theme'

const THEME_STORAGE_KEY = 'clawinput-theme-mode'

function getInitialThemeMode(): ThemeMode {
  if (typeof window === 'undefined') {
    return 'custom'
  }

  try {
    const storedTheme = window.localStorage.getItem(THEME_STORAGE_KEY)
    if (storedTheme && isThemeMode(storedTheme)) {
      return storedTheme
    }
  } catch {
    return 'custom'
  }

  return 'custom'
}

const themeMode = ref<ThemeMode>(getInitialThemeMode())
const resolvedTheme = computed<ResolvedTheme>(() => (themeMode.value === 'dark' ? 'dark' : 'light'))

function applyTheme() {
  if (typeof document !== 'undefined') {
    const root = document.documentElement
    root.dataset.theme = resolvedTheme.value
    root.dataset.themeMode = themeMode.value
    root.style.colorScheme = resolvedTheme.value
  }

  if (typeof window !== 'undefined') {
    try {
      window.localStorage.setItem(THEME_STORAGE_KEY, themeMode.value)
    } catch {
      // Ignore storage failures and keep the in-memory theme.
    }
  }
}

applyTheme()

function setThemeMode(nextMode: ThemeMode) {
  themeMode.value = nextMode
  applyTheme()
}

export function useTheme() {
  return {
    themeMode,
    resolvedTheme,
    setThemeMode,
  }
}
