import { computed, ref } from 'vue'
import { isLocale, messages, SUPPORTED_LOCALES, type Locale } from '@/i18n/messages'

const LOCALE_STORAGE_KEY = 'clawinput-locale'

function detectLocale(): Locale {
  if (typeof navigator === 'undefined') {
    return 'en'
  }

  const candidates = [...(navigator.languages ?? []), navigator.language]
  return candidates.some((entry) => entry?.toLowerCase().startsWith('zh')) ? 'zh-CN' : 'en'
}

function getInitialLocale(): Locale {
  if (typeof window === 'undefined') {
    return 'en'
  }

  try {
    const storedLocale = window.localStorage.getItem(LOCALE_STORAGE_KEY)
    if (storedLocale && isLocale(storedLocale)) {
      return storedLocale
    }
  } catch {
    return detectLocale()
  }

  return detectLocale()
}

function applyLocale(nextLocale: Locale) {
  if (typeof document !== 'undefined') {
    document.documentElement.lang = nextLocale
  }

  if (typeof window !== 'undefined') {
    try {
      window.localStorage.setItem(LOCALE_STORAGE_KEY, nextLocale)
    } catch {
      // Ignore storage failures and keep the in-memory locale.
    }
  }
}

const locale = ref<Locale>(getInitialLocale())

applyLocale(locale.value)

const strings = computed(() => messages[locale.value])

function setLocale(nextLocale: Locale) {
  locale.value = nextLocale
  applyLocale(nextLocale)
}

export function useI18n() {
  return {
    locale,
    locales: SUPPORTED_LOCALES,
    strings,
    setLocale,
  }
}
