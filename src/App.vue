<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
import ModelConfigModal from '@/components/ModelConfigModal.vue'
import { useI18n } from '@/composables/useI18n'
import { useTheme } from '@/composables/useTheme'
import { useWindowTitle } from '@/composables/useWindowTitle'
import { THEME_MODES } from '@/theme/theme'
import type { ModelConfig } from '@/types/model'
import {
  resolveActionId,
  type AssistantAction,
  type AssistantBootstrap,
  type AssistantHistoryEntry,
  type AssistantResult,
  type OpenPayload,
} from '@/types/assistant'
import { formatInvokeError, type StatusTone } from '@/utils/status'
import { formatTimestamp, previewText } from '@/utils/text'

type StatusKey =
  | 'idle'
  | 'selectionCaptured'
  | 'clipboardFallback'
  | 'emptyInput'
  | 'processing'
  | 'resultsReady'
  | 'noSuggestions'
  | 'copied'
  | 'pasted'
  | 'historyLoaded'
  | 'historyCleared'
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

type ResultsErrorState = {
  title: string
  message: string
}

const currentWindow = getCurrentWebviewWindow()

const DEFAULT_STATUS: StatusState = {
  tone: 'neutral',
  key: 'idle',
}

const textareaRef = ref<HTMLTextAreaElement | null>(null)

const { locale, locales, setLocale, strings } = useI18n()
const { themeMode, resolvedTheme, setThemeMode } = useTheme()

const input = ref('')
const actions = ref<AssistantAction[]>([])
const results = ref<AssistantResult[]>([])
const history = ref<AssistantHistoryEntry[]>([])
const modelConfigs = ref<ModelConfig[]>([])
const activeModelConfig = ref<ModelConfig | null>(null)
const selectedActionId = ref<string | null>(null)
const busyActionId = ref<string | null>(null)
const status = ref<StatusState>(DEFAULT_STATUS)
const isPasting = ref(false)
const isModelManagerOpen = ref(false)
const resultsError = ref<ResultsErrorState | null>(null)

const selectedAction = computed(
  () => actions.value.find((action) => action.id === selectedActionId.value) ?? null,
)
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
  'text' in effectiveStatus.value ? effectiveStatus.value.text : strings.value.status[effectiveStatus.value.key],
)
const selectedActionSummary = computed(() =>
  selectedAction.value ? previewText(selectedAction.value.prompt, 140) : strings.value.overview.noFlowDescription,
)
const primaryButtonLabel = computed(() =>
  selectedAction.value ? strings.value.input.primaryButton(selectedAction.value.label) : strings.value.input.emptyAction,
)
const footerHelper = computed(() =>
  hasActiveModel.value
    ? selectedAction.value
      ? strings.value.actions.rerunHint(selectedAction.value.label)
      : strings.value.actions.defaultHint
    : strings.value.models.noActiveHelper,
)
const resultsBadgeLabel = computed(() =>
  busyActionId.value
    ? strings.value.actions.pending
    : results.value.length > 0
      ? strings.value.results.count(results.value.length)
      : strings.value.results.emptyCount,
)
const actionCards = computed(() =>
  actions.value.map((action) => ({
    id: action.id,
    label: action.label,
    preview: previewText(action.prompt, 96),
    active: action.id === selectedActionId.value,
  })),
)
const historyItems = computed(() =>
  [...history.value]
    .sort((left, right) => right.timestamp - left.timestamp)
    .map((entry, index) => ({
      key: `${entry.timestamp}-${entry.action_id}-${index}`,
      entry,
      actionLabel: actions.value.find((action) => action.id === entry.action_id)?.label ?? entry.action_id,
      inputPreview: previewText(entry.input_text),
      outputPreview: previewText(entry.results[0]?.text ?? strings.value.history.resultFallback),
      timestampLabel: formatTimestamp(entry.timestamp, locale.value),
    })),
)
const inputLineCount = computed(() => {
  if (!input.value) {
    return 0
  }

  return input.value.split(/\r?\n/).length
})
const canRun = computed(
  () =>
    Boolean(selectedAction.value) &&
    hasActiveModel.value &&
    busyActionId.value === null &&
    !isPasting.value,
)
const overviewMetrics = computed(() => [
  {
    label: strings.value.overview.modelMetricLabel,
    value: activeModelConfig.value?.name ?? strings.value.overview.metricValueEmpty,
  },
  {
    label: strings.value.overview.actionMetricLabel,
    value: selectedAction.value?.label ?? strings.value.overview.metricValueEmpty,
  },
  {
    label: strings.value.overview.historyMetricLabel,
    value: strings.value.history.count(history.value.length),
  },
  {
    label: strings.value.overview.themeMetricLabel,
    value: strings.value.controls.themes[themeMode.value],
  },
  {
    label: strings.value.overview.localeMetricLabel,
    value: strings.value.controls.languages[locale.value],
  },
])
const languageOptions = computed(() =>
  locales.map((entry) => ({
    label: strings.value.controls.languages[entry],
    value: entry,
  })),
)
const themeOptions = computed(() =>
  THEME_MODES.map((entry) => ({
    label: strings.value.controls.themes[entry],
    value: entry,
  })),
)
const windowTitle = computed(() => `${strings.value.app.eyebrow} | ${strings.value.app.title}`)
const cleanupFns: Array<() => void> = []
let disposed = false

useWindowTitle(windowTitle)

function clearResultsError() {
  resultsError.value = null
}

function setResultsError(message: string, title = strings.value.status.genericError) {
  resultsError.value = {
    title,
    message,
  }
}

function focusInput() {
  window.requestAnimationFrame(() => {
    textareaRef.value?.focus()
  })
}

function handleInputChange(event: Event) {
  input.value = (event.target as HTMLTextAreaElement).value
  clearResultsError()
}

function handleModelSelect(event: Event) {
  const id = (event.target as HTMLSelectElement).value
  if (id) {
    void handleActiveModelChange(id)
  }
}

function selectAction(actionId: string) {
  selectedActionId.value = actionId
  clearResultsError()
}

async function loadBootstrap() {
  try {
    const [nextActions, bootstrap, nextModelConfigs, nextActiveModelConfig] = await Promise.all([
      invoke<AssistantAction[]>('list_actions'),
      invoke<AssistantBootstrap>('get_app_bootstrap'),
      invoke<ModelConfig[]>('get_model_configs'),
      invoke<ModelConfig | null>('get_active_model_config'),
    ])

    actions.value = nextActions
    history.value = bootstrap.history
    modelConfigs.value = nextModelConfigs
    activeModelConfig.value = nextActiveModelConfig
    selectedActionId.value = resolveActionId(bootstrap.lastAction, nextActions)
    clearResultsError()
    status.value = nextActions.length === 0
      ? { tone: 'error', text: strings.value.actions.emptyDescription }
      : DEFAULT_STATUS
  } catch (error) {
    const message = formatInvokeError(error, strings.value.actions.unavailable)

    actions.value = []
    history.value = []
    modelConfigs.value = []
    activeModelConfig.value = null
    selectedActionId.value = null
    setResultsError(message)
    status.value = {
      tone: 'error',
      text: message,
    }
  } finally {
    focusInput()
  }
}

async function refreshHistory() {
  history.value = await invoke<AssistantHistoryEntry[]>('get_history')
}

async function refreshModelState() {
  const [nextModelConfigs, nextActiveModelConfig] = await Promise.all([
    invoke<ModelConfig[]>('get_model_configs'),
    invoke<ModelConfig | null>('get_active_model_config'),
  ])

  modelConfigs.value = nextModelConfigs
  activeModelConfig.value = nextActiveModelConfig
}

async function runAction(actionId: string) {
  if (!hasActiveModel.value) {
    results.value = []
    setResultsError(strings.value.models.noActiveDescription, strings.value.models.noActiveTitle)
    status.value = {
      tone: 'error',
      text: strings.value.models.noActiveStatus,
    }
    return
  }

  if (!input.value.trim()) {
    results.value = []
    setResultsError(strings.value.status.emptyInput, strings.value.input.title)
    status.value = {
      tone: 'error',
      key: 'emptyInput',
    }
    return
  }

  busyActionId.value = actionId
  selectedActionId.value = actionId
  results.value = []
  clearResultsError()
  status.value = {
    tone: 'neutral',
    key: 'processing',
  }

  try {
    const nextResults = await invoke<AssistantResult[]>('run_action', {
      input: input.value,
      action: actionId,
    })

    results.value = nextResults
    status.value = {
      tone: nextResults.length > 0 ? 'success' : 'neutral',
      key: nextResults.length > 0 ? 'resultsReady' : 'noSuggestions',
    }
    await refreshHistory()
  } catch (error) {
    const message = formatInvokeError(error, strings.value.status.genericError)

    results.value = []
    setResultsError(message)
    status.value = {
      tone: 'error',
      text: message,
    }
  } finally {
    busyActionId.value = null
  }
}

function runSelectedAction() {
  if (!selectedAction.value) {
    status.value = {
      tone: 'error',
      text: strings.value.actions.emptyDescription,
    }
    return
  }

  void runAction(selectedAction.value.id)
}

async function copyResult(result: AssistantResult) {
  try {
    await invoke('copy_result', { text: result.text })
    status.value = {
      tone: 'success',
      key: 'copied',
    }
  } catch (error) {
    status.value = {
      tone: 'error',
      text: formatInvokeError(error, strings.value.status.genericError),
    }
  }
}

async function replaceResult(result: AssistantResult) {
  isPasting.value = true

  try {
    await invoke('paste_result', { text: result.text })
    status.value = {
      tone: 'success',
      key: 'pasted',
    }
  } catch (error) {
    status.value = {
      tone: 'error',
      text: formatInvokeError(error, strings.value.status.genericError),
    }
  } finally {
    isPasting.value = false
  }
}

async function clearHistory() {
  try {
    await invoke('clear_history')
    history.value = []
    status.value = {
      tone: 'success',
      key: 'historyCleared',
    }
  } catch (error) {
    status.value = {
      tone: 'error',
      text: formatInvokeError(error, strings.value.status.genericError),
    }
  }
}

async function openSuggestionMode() {
  if (!hasActiveModel.value) {
    status.value = {
      tone: 'error',
      text: strings.value.models.noActiveStatus,
    }
    return
  }

  try {
    await invoke('open_suggestion_window', {
      sourceText: input.value,
    })
  } catch (error) {
    status.value = {
      tone: 'error',
      text: formatInvokeError(error, strings.value.status.genericError),
    }
  }
}

function applyHistoryEntry(entry: AssistantHistoryEntry) {
  input.value = entry.input_text
  results.value = entry.results
  selectedActionId.value = resolveActionId(entry.action_id, actions.value)
  clearResultsError()
  status.value = {
    tone: 'success',
    key: 'historyLoaded',
  }
  focusInput()
}

async function handleActiveModelChange(id: string) {
  try {
    const nextActiveConfig = await invoke<ModelConfig>('set_active_model_config', { id })
    activeModelConfig.value = nextActiveConfig
    await refreshModelState()
    clearResultsError()
    status.value = {
      tone: 'success',
      text: strings.value.modelManager.activeMessage(nextActiveConfig.name),
    }
  } catch (error) {
    status.value = {
      tone: 'error',
      text: formatInvokeError(error, strings.value.status.genericError),
    }
  }
}

function handleModelManagerChange(nextConfigs: ModelConfig[], nextActiveConfig: ModelConfig | null) {
  modelConfigs.value = nextConfigs
  activeModelConfig.value = nextActiveConfig

  if (!nextActiveConfig) {
    results.value = []
    setResultsError(strings.value.models.noActiveDescription, strings.value.models.noActiveTitle)
    status.value = {
      tone: 'error',
      text: strings.value.models.noActiveStatus,
    }
    return
  }

  clearResultsError()
  status.value = {
    tone: 'success',
    text: strings.value.modelManager.activeMessage(nextActiveConfig.name),
  }
}

function handleModelManagerStatus(message: string, tone: StatusTone) {
  status.value = {
    tone,
    text: message,
  }
}

async function closeWindow() {
  try {
    await invoke('close_window')
  } catch (error) {
    status.value = {
      tone: 'error',
      text: formatInvokeError(error, strings.value.status.genericError),
    }
  }
}

onMounted(() => {
  void loadBootstrap()

  void currentWindow.listen<OpenPayload>('assistant://opened', (event) => {
    input.value = event.payload.input
    results.value = []
    clearResultsError()
    selectedActionId.value = actions.value.length === 0
      ? event.payload.lastAction || selectedActionId.value
      : resolveActionId(event.payload.lastAction, actions.value)
    status.value = {
      tone: 'neutral',
      key: event.payload.input.trim() ? 'selectionCaptured' : 'clipboardFallback',
    }
    focusInput()
  }).then((unlisten) => {
    if (disposed) {
      unlisten()
      return
    }

    cleanupFns.push(unlisten)
  })

  const handleKeydown = (event: KeyboardEvent) => {
    if (event.key === 'Escape') {
      event.preventDefault()

      if (isModelManagerOpen.value) {
        isModelManagerOpen.value = false
        return
      }

      void closeWindow()
      return
    }

    if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') {
      event.preventDefault()
      runSelectedAction()
    }
  }

  window.addEventListener('keydown', handleKeydown)
  cleanupFns.push(() => window.removeEventListener('keydown', handleKeydown))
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
  <ModelConfigModal
    :active-config-id="activeModelConfig?.id ?? null"
    :configs="modelConfigs"
    :open="isModelManagerOpen"
    @close="isModelManagerOpen = false"
    @configs-change="handleModelManagerChange"
    @status-change="handleModelManagerStatus"
  />

  <div class="app-shell">
    <header class="hero">
      <div class="hero__copy">
        <p class="eyebrow">{{ strings.app.eyebrow }}</p>
        <h1 class="hero__title">{{ strings.app.title }}</h1>
        <p class="hero__subtitle">{{ strings.app.subtitle }}</p>
      </div>

      <div class="hero__side">
        <div class="message-banner hero__status" :class="`message-banner--${effectiveStatus.tone}`">
          <p class="message-banner__label">{{ strings.overview.title }}</p>
          <strong>{{ statusMessage }}</strong>
          <p>{{ footerHelper }}</p>
        </div>

        <div class="hero__actions">
          <button class="btn btn--secondary" type="button" @click="openSuggestionMode">
            {{ strings.suggestion.subtitle }}
          </button>
          <button class="btn btn--ghost" type="button" @click="isModelManagerOpen = true">
            {{ strings.models.manageLabel }}
          </button>
          <button class="btn btn--danger" type="button" @click="closeWindow">
            {{ strings.modelManager.closeLabel }}
          </button>
        </div>
      </div>
    </header>

    <section class="overview-grid">
      <article v-for="metric in overviewMetrics" :key="metric.label" class="metric-card">
        <span>{{ metric.label }}</span>
        <strong>{{ metric.value }}</strong>
      </article>

      <article class="metric-card metric-card--flow">
        <span>{{ strings.overview.currentFlowLabel }}</span>
        <strong>{{ selectedAction?.label ?? strings.overview.metricValueEmpty }}</strong>
        <p>
          {{
            selectedAction
              ? strings.overview.flowDescription(selectedAction.label)
              : strings.overview.noFlowDescription
          }}
        </p>
      </article>
    </section>

    <main class="dashboard-grid">
      <section class="workspace">
        <article class="panel panel--canvas">
          <div class="panel__header">
            <div>
              <p class="section-kicker">{{ strings.input.label }}</p>
              <h2 class="section-title">{{ strings.input.title }}</h2>
              <p class="section-subtitle">{{ strings.input.subtitle }}</p>
            </div>
            <span class="badge">
              {{ selectedAction?.label ?? strings.input.emptyAction }}
            </span>
          </div>

          <div class="canvas-summary">
            <div>
              <span>{{ strings.input.activeActionLabel }}</span>
              <strong>{{ selectedAction?.label ?? strings.input.emptyAction }}</strong>
            </div>
            <p>{{ selectedActionSummary }}</p>
          </div>

          <label class="sr-only" for="source-input">{{ strings.input.label }}</label>
          <textarea
            id="source-input"
            ref="textareaRef"
            class="canvas-textarea"
            :placeholder="strings.input.placeholder"
            :value="input"
            @input="handleInputChange"
          />

          <div class="canvas-footer">
            <div class="stat-row">
              <span class="tag">{{ strings.input.charCount(input.length) }}</span>
              <span class="tag">{{ strings.input.lineCount(inputLineCount) }}</span>
              <span class="tag">{{ strings.input.helperLabel }}</span>
            </div>

            <button class="btn btn--primary" :disabled="!canRun" type="button" @click="runSelectedAction">
              {{ primaryButtonLabel }}
            </button>
          </div>
        </article>

        <article class="panel panel--results">
          <div class="panel__header">
            <div>
              <p class="section-kicker">{{ strings.results.title }}</p>
              <h2 class="section-title">{{ strings.results.title }}</h2>
              <p class="section-subtitle">{{ strings.results.subtitle }}</p>
            </div>
            <span class="badge">{{ resultsBadgeLabel }}</span>
          </div>

          <div class="message-banner" :class="`message-banner--${effectiveStatus.tone}`">
            <strong>{{ statusMessage }}</strong>
          </div>

          <div v-if="resultsError" class="message-banner message-banner--error">
            <strong>{{ resultsError.title }}</strong>
            <p>{{ resultsError.message }}</p>
          </div>

          <div v-if="busyActionId" class="skeleton-stack">
            <div class="skeleton-card" />
            <div class="skeleton-card" />
            <div class="skeleton-card" />
          </div>

          <div v-else-if="results.length === 0" class="empty-state">
            <h3>{{ strings.results.emptyTitle }}</h3>
            <p>{{ strings.results.emptyDescription }}</p>
          </div>

          <div v-else class="result-list">
            <article v-for="(result, index) in results" :key="`${index}-${result.label ?? 'result'}`" class="result-card">
              <div class="result-card__header">
                <div>
                  <h3>{{ result.label ?? strings.results.option(index + 1) }}</h3>
                  <p>{{ strings.results.option(index + 1) }}</p>
                </div>
                <div class="result-card__actions">
                  <button
                    class="btn btn--ghost btn--small"
                    :disabled="busyActionId !== null || isPasting"
                    type="button"
                    @click="copyResult(result)"
                  >
                    {{ strings.results.copy }}
                  </button>
                  <button
                    class="btn btn--secondary btn--small"
                    :disabled="busyActionId !== null || isPasting"
                    type="button"
                    @click="replaceResult(result)"
                  >
                    {{ strings.results.replace }}
                  </button>
                </div>
              </div>

              <pre class="result-card__body">{{ result.text }}</pre>
            </article>
          </div>
        </article>
      </section>

      <aside class="side-rail">
        <article class="panel panel--soft panel--accented">
          <div class="panel__header">
            <div>
              <p class="section-kicker">{{ strings.models.selectorLabel }}</p>
              <h2 class="section-title">{{ strings.models.selectorLabel }}</h2>
              <p class="section-subtitle">
                {{
                  activeModelConfig
                    ? `${strings.models.providerType(activeModelConfig.provider_type)} / ${activeModelConfig.model}`
                    : strings.models.noActiveDescription
                }}
              </p>
            </div>
            <span class="badge">{{ strings.models.connectionCount(modelConfigs.length) }}</span>
          </div>

          <select
            class="field-control"
            :disabled="busyActionId !== null || isPasting || modelConfigs.length === 0"
            :value="activeModelConfig?.id ?? ''"
            @change="handleModelSelect"
          >
            <option disabled value="">{{ strings.models.emptyLabel }}</option>
            <option v-for="config in modelConfigs" :key="config.id" :value="config.id">
              {{ config.name }}
            </option>
          </select>

          <div class="panel-actions">
            <button class="btn btn--secondary" type="button" @click="isModelManagerOpen = true">
              {{ strings.models.manageLabel }}
            </button>
          </div>
        </article>

        <article class="panel panel--soft">
          <div class="panel__header">
            <div>
              <p class="section-kicker">{{ strings.actions.title }}</p>
              <h2 class="section-title">{{ strings.actions.title }}</h2>
              <p class="section-subtitle">{{ strings.actions.subtitle }}</p>
            </div>
          </div>

          <div v-if="actionCards.length === 0" class="empty-state">
            <h3>{{ strings.actions.emptyTitle }}</h3>
            <p>{{ strings.actions.emptyDescription }}</p>
          </div>

          <div v-else class="action-list">
            <button
              v-for="action in actionCards"
              :key="action.id"
              class="action-card"
              :class="{ 'is-active': action.active }"
              type="button"
              @click="selectAction(action.id)"
            >
              <div class="action-card__head">
                <strong>{{ action.label }}</strong>
                <span class="badge" :class="{ 'badge--strong': action.active }">
                  {{ action.active ? strings.input.activeActionLabel : strings.actions.chooseLabel }}
                </span>
              </div>
              <p>{{ action.preview }}</p>
            </button>
          </div>
        </article>

        <article class="panel panel--soft">
          <div class="panel__header">
            <div>
              <p class="section-kicker">{{ strings.controls.settingsTitle }}</p>
              <h2 class="section-title">{{ strings.controls.settingsTitle }}</h2>
              <p class="section-subtitle">{{ strings.controls.settingsDescription }}</p>
            </div>
          </div>

          <div class="settings-block">
            <label class="settings-block__label">{{ strings.controls.languageLabel }}</label>
            <p class="settings-block__description">{{ strings.controls.languageDescription }}</p>
            <div class="segmented-control">
              <button
                v-for="option in languageOptions"
                :key="option.value"
                class="segmented-control__button"
                :class="{ 'is-active': locale === option.value }"
                type="button"
                @click="setLocale(option.value)"
              >
                {{ option.label }}
              </button>
            </div>
          </div>

          <div class="settings-block">
            <label class="settings-block__label">{{ strings.controls.themeLabel }}</label>
            <p class="settings-block__description">{{ strings.controls.themeDescription }}</p>
            <div class="segmented-control">
              <button
                v-for="option in themeOptions"
                :key="option.value"
                class="segmented-control__button"
                :class="{ 'is-active': themeMode === option.value }"
                type="button"
                @click="setThemeMode(option.value)"
              >
                {{ option.label }}
              </button>
            </div>
          </div>

          <div class="stat-row">
            <span class="tag">{{ strings.controls.themeLabel }}: {{ strings.controls.themes[themeMode] }}</span>
            <span class="tag">{{ strings.controls.appliedThemeLabel }}: {{ strings.controls.themes[resolvedTheme] }}</span>
            <span class="tag">{{ strings.controls.windowShortcutsLabel }}: {{ strings.app.openHint }}</span>
            <span class="tag">{{ strings.app.closeHint }}</span>
          </div>
        </article>

        <article class="panel panel--soft">
          <div class="panel__header">
            <div>
              <p class="section-kicker">{{ strings.history.title }}</p>
              <h2 class="section-title">{{ strings.history.title }}</h2>
              <p class="section-subtitle">{{ strings.history.subtitle }}</p>
            </div>
            <button class="btn btn--ghost btn--small" :disabled="historyItems.length === 0" type="button" @click="clearHistory">
              {{ strings.history.clear }}
            </button>
          </div>

          <div v-if="historyItems.length === 0" class="empty-state">
            <h3>{{ strings.history.emptyTitle }}</h3>
            <p>{{ strings.history.emptyDescription }}</p>
          </div>

          <div v-else class="history-list">
            <article v-for="item in historyItems" :key="item.key" class="history-card">
              <div class="history-card__top">
                <div>
                  <strong>{{ item.actionLabel }}</strong>
                  <p>{{ item.timestampLabel }}</p>
                </div>
                <button class="btn btn--ghost btn--small" type="button" @click="applyHistoryEntry(item.entry)">
                  {{ strings.history.useAgain }}
                </button>
              </div>
              <p class="history-card__preview">{{ item.inputPreview }}</p>
              <div class="history-card__footer">
                <span>{{ strings.history.latestOutputLabel }}</span>
                <strong>{{ item.outputPreview }}</strong>
              </div>
            </article>
          </div>
        </article>
      </aside>
    </main>

    <footer class="footer-strip">
      <div>
        <span>{{ statusMessage }}</span>
      </div>
      <div>
        <span>{{ footerHelper }}</span>
      </div>
    </footer>
  </div>
</template>
