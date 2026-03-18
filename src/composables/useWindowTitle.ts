import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
import { onMounted, toValue, watch, type MaybeRefOrGetter } from 'vue'

const currentWindow = getCurrentWebviewWindow()

function applyWindowTitle(title: string) {
  if (typeof document !== 'undefined') {
    document.title = title
  }

  void currentWindow.setTitle(title).catch(() => {
    // Ignore title-sync failures so UI state remains unaffected.
  })
}

export function useWindowTitle(title: MaybeRefOrGetter<string>) {
  const syncTitle = () => {
    applyWindowTitle(toValue(title))
  }

  onMounted(syncTitle)

  watch(
    () => toValue(title),
    (nextTitle) => {
      applyWindowTitle(nextTitle)
    },
    { immediate: true },
  )
}
