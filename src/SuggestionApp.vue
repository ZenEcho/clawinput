<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
import { useI18n } from '@/composables/useI18n'
import { useTheme } from '@/composables/useTheme'
import { useWindowTitle } from '@/composables/useWindowTitle'
import type { AssistantBootstrap } from '@/types/assistant'
import type { ModelConfig } from '@/types/model'
import {
  resolveSuggestionActionId,
  type ForegroundAppInfo,
  type SuggestionAction,
  type SuggestionOpenPayload,
  type SuggestionResult,
} from '@/types/suggestion'
import { formatInvokeError, type StatusTone } from '@/utils/status'

type StatusKey =
  | 'idle'
  | 'captured'
  | 'emptySource'
  | 'loading'
  | 'ready'
  | 'noSuggestions'
  | 'copied'
  | 'accepted'
  | 'genericError'

type StatusState =
  | {
      tone: StatusTone
      key: StatusKey
    }
  | {
      tone: StatusTone
      text: string
    }

const currentWindow = getCurrentWebviewWindow()

const DEFAULT_STATUS: StatusState = {
  tone: 'neutral',
  key: 'idle',
}

const { strings } = useI18n()
useTheme()

const activeModelConfig = ref<ModelConfig | null>(null)
const sourceText = ref('')
const actions = ref<SuggestionAction[]>([])
const results = ref<SuggestionResult[]>([])
const selectedActionId = ref<string | null>(null)
const selectedResultIndex = ref(0)
const busyActionId = ref<string | null>(null)
const status = ref<StatusState>(DEFAULT_STATUS)
const appInfo = ref<ForegroundAppInfo | null>(null)
const captureSource = ref<SuggestionOpenPayload['captureSource']>('empty')
const autoTriggered = ref(false)

const selectedResult = computed(() => results.value[selectedResultIndex.value] ?? null)
const hasActiveModel = computed(() => activeModelConfig.value !== null)
const effectiveStatus = computed<StatusState>(() =>
  hasActiveModel.value
    ? status.value
    : {
        tone: 'error',
        text: strings.value.models.noActiveStatus,
      },
)
const statusMessage = computed(() =>
  'text' in effectiveStatus.value
    ? effectiveStatus.value.text
    : strings.value.suggestion.status[effectiveStatus.value.key],
)
const statusHelper = computed(() =>
  hasActiveModel.value
    ? selectedResult.value
      ? strings.value.suggestion.selectionHint(selectedResultIndex.value + 1, results.value.length)
      : strings.value.suggestion.defaultHint
    : strings.value.models.noActiveHelper,
)
const sourceMeta = computed(() => [
  strings.value.suggestion.captureSources[captureSource.value],
  ...(appInfo.value?.heuristicCategory ? [strings.value.suggestion.appCategory(appInfo.value.heuristicCategory)] : []),
  ...(appInfo.value?.executableName ? [appInfo.value.executableName] : []),
  ...(autoTriggered.value ? [strings.value.suggestion.autoTriggerBadge] : []),
])
const providerChips = computed(() =>
  activeModelConfig.value
    ? [
        strings.value.models.providerType(activeModelConfig.value.provider_type),
        activeModelConfig.value.name,
        activeModelConfig.value.model,
      ]
    : [],
)
const actionCards = computed(() =>
  actions.value.map((action) => ({
    id: action.id,
    label: action.label,
    active: action.id === selectedActionId.value,
  })),
)
const windowTitle = computed(() => `${strings.value.suggestion.title} | ${strings.value.suggestion.subtitle}`)

const cleanupFns: Array<() => void> = []
let disposed = false

useWindowTitle(windowTitle)

async function loadBootstrap() {
  try {
    const [nextActions, bootstrap, nextActiveModelConfig] = await Promise.all([
      invoke<SuggestionAction[]>('get_suggestion_actions'),
      invoke<AssistantBootstrap>('get_app_bootstrap'),
      invoke<ModelConfig | null>('get_active_model_config'),
    ])

    if (disposed) {
      return
    }

    actions.value = nextActions
    activeModelConfig.value = nextActiveModelConfig
    selectedActionId.value = resolveSuggestionActionId(bootstrap.lastSuggestionAction, nextActions)
    status.value = nextActions.length === 0
      ? { tone: 'error', text: strings.value.suggestion.emptyDescription }
      : DEFAULT_STATUS
  } catch (error) {
    if (disposed) {
      return
    }

    actions.value = []
    activeModelConfig.value = null
    selectedActionId.value = null
    status.value = {
      tone: 'error',
      text: formatInvokeError(error, strings.value.suggestion.status.genericError),
    }
  }
}

async function handleSuggestionOpened(payload: SuggestionOpenPayload) {
  const nextActionId = resolveSuggestionActionId(payload.lastAction, actions.value)
  const nextActiveModelConfig = await invoke<ModelConfig | null>('get_active_model_config')

  if (disposed) {
    return
  }

  activeModelConfig.value = nextActiveModelConfig
  sourceText.value = payload.sourceText
  appInfo.value = payload.appInfo
  captureSource.value = payload.captureSource
  autoTriggered.value = payload.autoTriggered
  results.value = []
  selectedResultIndex.value = 0
  selectedActionId.value = nextActionId
  status.value = {
    tone: payload.sourceText.trim() ? 'neutral' : 'error',
    key: payload.sourceText.trim() ? 'captured' : 'emptySource',
  }

  if (payload.sourceText.trim() && nextActionId && nextActiveModelConfig) {
    await runSuggestionAction(nextActionId, payload.sourceText, nextActiveModelConfig)
  }
}

async function runSuggestionAction(
  actionId: string,
  nextSourceText = sourceText.value,
  currentActiveModelConfig = activeModelConfig.value,
) {
  if (!currentActiveModelConfig) {
    results.value = []
    status.value = {
      tone: 'error',
      text: strings.value.models.noActiveStatus,
    }
    return
  }

  if (!nextSourceText.trim()) {
    results.value = []
    status.value = {
      tone: 'error',
      key: 'emptySource',
    }
    return
  }

  busyActionId.value = actionId
  selectedActionId.value = actionId
  status.value = {
    tone: 'neutral',
    key: 'loading',
  }

  try {
    const nextResults = await invoke<SuggestionResult[]>('run_suggestion_action', {
      sourceText: nextSourceText,
      actionId,
    })

    if (disposed) {
      return
    }

    results.value = nextResults
    selectedResultIndex.value = 0
    status.value = {
      tone: nextResults.length > 0 ? 'success' : 'neutral',
      key: nextResults.length > 0 ? 'ready' : 'noSuggestions',
    }
  } catch (error) {
    if (disposed) {
      return
    }

    results.value = []
    status.value = {
      tone: 'error',
      text: formatInvokeError(error, strings.value.suggestion.status.genericError),
    }
  } finally {
    if (!disposed) {
      busyActionId.value = null
    }
  }
}

async function copySuggestion(text: string) {
  try {
    await invoke('copy_result', { text })

    if (!disposed) {
      status.value = {
        tone: 'success',
        key: 'copied',
      }
    }
  } catch (error) {
    if (!disposed) {
      status.value = {
        tone: 'error',
        text: formatInvokeError(error, strings.value.suggestion.status.genericError),
      }
    }
  }
}

async function acceptSuggestion(text: string) {
  try {
    await invoke('accept_suggestion', { text })

    if (!disposed) {
      status.value = {
        tone: 'success',
        key: 'accepted',
      }
    }
  } catch (error) {
    if (!disposed) {
      status.value = {
        tone: 'error',
        text: formatInvokeError(error, strings.value.suggestion.status.genericError),
      }
    }
  }
}

async function openAssistant() {
  try {
    await invoke('open_assistant_window', {
      input: sourceText.value,
    })
  } catch (error) {
    if (!disposed) {
      status.value = {
        tone: 'error',
        text: formatInvokeError(error, strings.value.suggestion.status.genericError),
      }
    }
  }
}

async function closeSuggestionWindow() {
  try {
    await invoke('close_suggestion_window')
  } catch (error) {
    if (!disposed) {
      status.value = {
        tone: 'error',
        text: formatInvokeError(error, strings.value.suggestion.status.genericError),
      }
    }
  }
}

function handleActionSelect(actionId: string) {
  void runSuggestionAction(actionId)
}

function handleAcceptSuggestion(index: number) {
  const result = results.value[index]
  if (result) {
    void acceptSuggestion(result.text)
  }
}

function handleCopySuggestion(index: number) {
  const result = results.value[index]
  if (result) {
    void copySuggestion(result.text)
  }
}

function handleSuggestionSelect(index: number) {
  selectedResultIndex.value = index
}

function handleWindowKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    event.preventDefault()
    void closeSuggestionWindow()
    return
  }

  if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') {
    event.preventDefault()
    void openAssistant()
    return
  }

  if (event.key === 'Enter' && selectedResult.value) {
    event.preventDefault()
    void acceptSuggestion(selectedResult.value.text)
    return
  }

  if ((event.key === 'Tab' || event.key === 'ArrowDown') && results.value.length > 0) {
    event.preventDefault()
    selectedResultIndex.value = (selectedResultIndex.value + 1) % results.value.length
    return
  }

  if (event.key === 'ArrowUp' && results.value.length > 0) {
    event.preventDefault()
    selectedResultIndex.value = (selectedResultIndex.value - 1 + results.value.length) % results.value.length
  }
}

onMounted(() => {
  void loadBootstrap()

  window.addEventListener('keydown', handleWindowKeydown)
  cleanupFns.push(() => window.removeEventListener('keydown', handleWindowKeydown))

  void currentWindow.listen<SuggestionOpenPayload>('suggestion://opened', (event) => {
    void handleSuggestionOpened(event.payload).catch((error: unknown) => {
      if (!disposed) {
        status.value = {
          tone: 'error',
          text: formatInvokeError(error, strings.value.suggestion.status.genericError),
        }
      }
    })
  }).then((unlisten) => {
    if (disposed) {
      unlisten()
      return
    }

    cleanupFns.push(unlisten)
  })
})

onUnmounted(() => {
  disposed = true

  while (cleanupFns.length > 0) {
    const cleanup = cleanupFns.pop()
    cleanup?.()
  }
})
</script>

<template>
  <div class="suggestion-shell">
    <header class="suggestion-header">
      <div>
        <p class="eyebrow">{{ strings.suggestion.title }}</p>
        <h1 class="hero__title hero__title--compact">{{ strings.suggestion.subtitle }}</h1>
        <p class="hero__subtitle">{{ strings.suggestion.emptyDescription }}</p>
      </div>

      <div class="suggestion-header__actions">
        <button class="btn btn--secondary" type="button" @click="openAssistant">
          {{ strings.suggestion.openAssistant }}
        </button>
        <button class="btn btn--ghost" type="button" @click="closeSuggestionWindow">
          {{ strings.modelManager.closeLabel }}
        </button>
      </div>
    </header>

    <div class="message-banner suggestion-status" :class="`message-banner--${effectiveStatus.tone}`">
      <strong>{{ statusMessage }}</strong>
      <p>{{ statusHelper }}</p>
    </div>

    <main class="suggestion-grid">
      <section class="panel panel--soft">
        <div class="panel__header">
          <div>
            <p class="section-kicker">{{ strings.suggestion.sourceLabel }}</p>
            <h2 class="section-title">{{ strings.suggestion.sourceLabel }}</h2>
            <p class="section-subtitle">{{ strings.suggestion.actionHeading }}</p>
          </div>
        </div>

        <div class="stat-row">
          <span v-for="chip in sourceMeta" :key="chip" class="tag">{{ chip }}</span>
          <span v-for="chip in providerChips" :key="`provider-${chip}`" class="tag">{{ chip }}</span>
        </div>

        <pre class="source-preview">{{ sourceText || strings.suggestion.emptyDescription }}</pre>

        <div class="action-chip-list">
          <button
            v-for="action in actionCards"
            :key="action.id"
            class="chip-button"
            :class="{ 'is-active': action.active }"
            :disabled="!hasActiveModel || busyActionId !== null"
            type="button"
            @click="handleActionSelect(action.id)"
          >
            {{ action.label }}
          </button>
        </div>
      </section>

      <section class="panel">
        <div class="panel__header">
          <div>
            <p class="section-kicker">{{ strings.results.title }}</p>
            <h2 class="section-title">{{ strings.results.title }}</h2>
            <p class="section-subtitle">{{ strings.suggestion.shortcuts }}</p>
          </div>
          <span class="badge">{{ strings.results.count(results.length) }}</span>
        </div>

        <div v-if="busyActionId" class="skeleton-stack">
          <div class="skeleton-card" />
          <div class="skeleton-card" />
        </div>

        <div v-else-if="results.length === 0" class="empty-state">
          <h3>{{ strings.suggestion.emptyTitle }}</h3>
          <p>{{ strings.suggestion.defaultHint }}</p>
        </div>

        <div v-else class="suggestion-list">
          <article
            v-for="(result, index) in results"
            :key="`${index}-${result.label ?? 'suggestion'}`"
            class="suggestion-card"
            :class="{ 'is-selected': index === selectedResultIndex }"
            @click="handleSuggestionSelect(index)"
          >
            <div class="suggestion-card__header">
              <div>
                <h3>{{ result.label ?? strings.results.option(index + 1) }}</h3>
                <p>{{ strings.suggestion.selectionHint(index + 1, results.length) }}</p>
              </div>
              <span v-if="index === selectedResultIndex" class="badge badge--strong">
                {{ strings.suggestion.accept }}
              </span>
            </div>

            <pre class="result-card__body">{{ result.text }}</pre>

            <div class="result-card__actions">
              <button class="btn btn--ghost btn--small" type="button" @click.stop="handleCopySuggestion(index)">
                {{ strings.suggestion.copy }}
              </button>
              <button class="btn btn--primary btn--small" type="button" @click.stop="handleAcceptSuggestion(index)">
                {{ strings.suggestion.accept }}
              </button>
            </div>
          </article>
        </div>
      </section>
    </main>

    <footer class="footer-strip">
      <div>
        <span>{{ strings.suggestion.shortcuts }}</span>
      </div>
      <div>
        <span>{{ statusHelper }}</span>
      </div>
    </footer>
  </div>
</template>
