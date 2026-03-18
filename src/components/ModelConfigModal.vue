<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { useI18n } from '@/composables/useI18n'
import {
  DEFAULT_MODEL_CONFIG_INPUT,
  maskApiKey,
  toModelConfigInput,
  type ModelConfig,
  type ModelConfigInput,
  type ModelListResponse,
  type ModelTestResult,
  type ModelValidationErrors,
  type RemoteModelInfo,
} from '@/types/model'
import { formatInvokeError, type StatusTone } from '@/utils/status'

type BusyAction = 'testing' | 'fetching' | 'saving' | null

type ManagerStatus = {
  message: string
  tone: StatusTone
} | null

const props = defineProps<{
  open: boolean
  configs: ModelConfig[]
  activeConfigId: string | null
}>()

const emit = defineEmits<{
  close: []
  configsChange: [configs: ModelConfig[], activeConfig: ModelConfig | null]
  statusChange: [message: string, tone: StatusTone]
}>()

const { strings } = useI18n()

const draftId = ref<string | null>(null)
const draft = ref<ModelConfigInput>({ ...DEFAULT_MODEL_CONFIG_INPUT })
const validationErrors = ref<ModelValidationErrors>({})
const modelOptions = ref<RemoteModelInfo[]>([])
const busyAction = ref<BusyAction>(null)
const rowBusyKey = ref<string | null>(null)
const status = ref<ManagerStatus>(null)

const modelOptionListId = 'model-config-options'

const managerStrings = computed(() => strings.value.modelManager)
const activeConfig = computed(() => props.configs.find((config) => config.id === props.activeConfigId) ?? null)
const formTitle = computed(() =>
  draftId.value ? managerStrings.value.formTitleEdit : managerStrings.value.formTitleCreate,
)

function emitStatus(message: string, tone: StatusTone) {
  status.value = { message, tone }
  emit('statusChange', message, tone)
}

function resetLocalState() {
  draftId.value = null
  draft.value = { ...DEFAULT_MODEL_CONFIG_INPUT }
  validationErrors.value = {}
  modelOptions.value = []
  busyAction.value = null
  rowBusyKey.value = null
  status.value = null
}

function syncDraftFromConfig(config: ModelConfig, withStatus = false) {
  draftId.value = config.id
  draft.value = toModelConfigInput(config)
  validationErrors.value = {}
  modelOptions.value = []

  if (withStatus) {
    status.value = {
      message: managerStrings.value.editStatusMessage,
      tone: 'neutral',
    }
  }
}

function beginCreate(initialMessage = managerStrings.value.loadingMessage) {
  draftId.value = null
  draft.value = { ...DEFAULT_MODEL_CONFIG_INPUT }
  validationErrors.value = {}
  modelOptions.value = []
  status.value = {
    message: initialMessage,
    tone: 'neutral',
  }
}

function beginEdit(config: ModelConfig) {
  syncDraftFromConfig(config, true)
}

function clearValidation(field: keyof ModelValidationErrors) {
  if (!validationErrors.value[field]) {
    return
  }

  validationErrors.value = {
    ...validationErrors.value,
    [field]: undefined,
  }
}

function validateDraft(value: ModelConfigInput): ModelValidationErrors {
  const nextErrors: ModelValidationErrors = {}

  if (!value.name.trim()) {
    nextErrors.name = managerStrings.value.nameRequiredMessage
  }

  if (!value.base_url.trim()) {
    nextErrors.base_url = managerStrings.value.baseUrlRequiredMessage
  }

  if (!value.api_key.trim()) {
    nextErrors.api_key = managerStrings.value.apiKeyRequiredMessage
  }

  if (!value.model.trim()) {
    nextErrors.model = managerStrings.value.modelRequiredMessage
  }

  return nextErrors
}

function normalizeDraft(input: ModelConfigInput): ModelConfigInput {
  return {
    ...input,
    name: input.name.trim(),
    base_url: input.base_url.trim(),
    api_key: input.api_key.trim(),
    model: input.model.trim(),
  }
}

async function refreshState(preferredDraftId: string | null = draftId.value) {
  const [nextConfigs, nextActiveConfig] = await Promise.all([
    invoke<ModelConfig[]>('get_model_configs'),
    invoke<ModelConfig | null>('get_active_model_config'),
  ])

  emit('configsChange', nextConfigs, nextActiveConfig)

  if (nextConfigs.length === 0) {
    beginCreate(managerStrings.value.loadingMessage)
    return { nextConfigs, nextActiveConfig }
  }

  const preferred =
    (preferredDraftId && nextConfigs.find((config) => config.id === preferredDraftId)) ??
    (nextActiveConfig && nextConfigs.find((config) => config.id === nextActiveConfig.id)) ??
    nextConfigs[0]

  if (preferred) {
    syncDraftFromConfig(preferred)
  }

  return { nextConfigs, nextActiveConfig }
}

async function handleSave() {
  const nextErrors = validateDraft(draft.value)
  validationErrors.value = nextErrors

  if (Object.keys(nextErrors).length > 0) {
    const firstError = Object.values(nextErrors).find(
      (value): value is string => typeof value === 'string' && value.length > 0,
    )
    emitStatus(firstError ?? managerStrings.value.formHint, 'error')
    return
  }

  busyAction.value = 'saving'
  status.value = {
    message: managerStrings.value.savingMessage,
    tone: 'neutral',
  }

  try {
    const payload = normalizeDraft(draft.value)
    const saved = draftId.value
      ? await invoke<ModelConfig>('update_model_config', {
          payload: {
            id: draftId.value,
            config: payload,
          },
        })
      : await invoke<ModelConfig>('create_model_config', { payload })

    await refreshState(saved.id)
    emitStatus(
      draftId.value ? managerStrings.value.updatedMessage(saved.name) : managerStrings.value.createdMessage(saved.name),
      'success',
    )
  } catch (error) {
    emitStatus(formatInvokeError(error, strings.value.status.genericError), 'error')
  } finally {
    busyAction.value = null
  }
}

async function handleTest(input: ModelConfigInput, rowId?: string) {
  if (rowId) {
    rowBusyKey.value = `test:${rowId}`
  } else {
    busyAction.value = 'testing'
    status.value = {
      message: managerStrings.value.testingMessage,
      tone: 'neutral',
    }
  }

  try {
    const result = await invoke<ModelTestResult>('test_model_config', {
      payload: normalizeDraft(input),
    })

    emitStatus(result.message, result.success ? 'success' : 'error')
  } catch (error) {
    emitStatus(formatInvokeError(error, strings.value.status.genericError), 'error')
  } finally {
    if (rowId) {
      rowBusyKey.value = null
    } else {
      busyAction.value = null
    }
  }
}

async function handleFetchModels(input: ModelConfigInput, rowId?: string) {
  if (rowId) {
    rowBusyKey.value = `fetch:${rowId}`
  } else {
    busyAction.value = 'fetching'
    status.value = {
      message: managerStrings.value.fetchingMessage,
      tone: 'neutral',
    }
  }

  try {
    const response = await invoke<ModelListResponse>('fetch_models_for_config', {
      payload: normalizeDraft(input),
    })

    modelOptions.value = response.models
    emitStatus(managerStrings.value.fetchedModelsLabel(response.models.length), 'success')
  } catch (error) {
    emitStatus(formatInvokeError(error, strings.value.status.genericError), 'error')
  } finally {
    if (rowId) {
      rowBusyKey.value = null
    } else {
      busyAction.value = null
    }
  }
}

async function handleDelete(config: ModelConfig) {
  if (!window.confirm(managerStrings.value.confirmDelete(config.name))) {
    return
  }

  rowBusyKey.value = `delete:${config.id}`

  try {
    await invoke('delete_model_config', { id: config.id })
    await refreshState(config.id === draftId.value ? null : draftId.value)
    emitStatus(managerStrings.value.deletedMessage(config.name), 'success')
  } catch (error) {
    emitStatus(formatInvokeError(error, strings.value.status.genericError), 'error')
  } finally {
    rowBusyKey.value = null
  }
}

async function handleSetActive(config: ModelConfig) {
  rowBusyKey.value = `active:${config.id}`

  try {
    const nextActive = await invoke<ModelConfig>('set_active_model_config', { id: config.id })
    await refreshState(config.id)
    emitStatus(managerStrings.value.activeMessage(nextActive.name), 'success')
  } catch (error) {
    emitStatus(formatInvokeError(error, strings.value.status.genericError), 'error')
  } finally {
    rowBusyKey.value = null
  }
}

function resetDraft() {
  if (draftId.value) {
    const current = props.configs.find((config) => config.id === draftId.value)
    if (current) {
      syncDraftFromConfig(current, true)
      return
    }
  }

  beginCreate(managerStrings.value.formHint)
}

function isRowBusy(action: 'test' | 'fetch' | 'delete' | 'active', id: string) {
  return rowBusyKey.value === `${action}:${id}`
}

watch(
  () => props.open,
  (open) => {
    if (!open) {
      resetLocalState()
      return
    }

    if (props.configs.length === 0) {
      beginCreate(managerStrings.value.loadingMessage)
      return
    }

    const preferred = activeConfig.value ?? props.configs[0]
    if (preferred) {
      syncDraftFromConfig(preferred, true)
    }
  },
  { immediate: true },
)

watch(
  () => props.configs.map((config) => `${config.id}:${config.updated_at}`).join('|'),
  () => {
    if (!props.open || !draftId.value) {
      return
    }

    const current = props.configs.find((config) => config.id === draftId.value)
    if (current) {
      draft.value = toModelConfigInput(current)
    }
  },
)
</script>

<template>
  <Teleport to="body">
    <div v-if="open" class="modal-shell" role="presentation" @click.self="emit('close')">
      <section aria-modal="true" class="modal-panel modal-panel--wide" role="dialog">
        <header class="modal-header">
          <div class="modal-header__copy">
            <p class="eyebrow">{{ strings.app.eyebrow }}</p>
            <h2 class="section-title section-title--large">{{ managerStrings.title }}</h2>
            <p class="section-subtitle">{{ managerStrings.description }}</p>
          </div>

          <div class="modal-header__actions">
            <button class="btn btn--secondary" type="button" @click="beginCreate(managerStrings.formHint)">
              {{ managerStrings.createLabel }}
            </button>
            <button class="btn btn--ghost" type="button" @click="emit('close')">
              {{ managerStrings.closeLabel }}
            </button>
          </div>
        </header>

        <div class="modal-grid">
          <section class="panel panel--soft">
            <div class="panel__header">
              <div>
                <p class="section-kicker">{{ managerStrings.listTitle }}</p>
                <h3 class="section-title">{{ managerStrings.listTitle }}</h3>
                <p class="section-subtitle">{{ managerStrings.listDescription }}</p>
              </div>
              <span class="badge">{{ strings.models.connectionCount(configs.length) }}</span>
            </div>

            <div v-if="configs.length > 0" class="config-list">
              <article
                v-for="config in configs"
                :key="config.id"
                class="config-card"
                :class="{
                  'is-active': config.id === activeConfigId,
                  'is-editing': config.id === draftId,
                }"
              >
                <div class="config-card__top">
                  <div>
                    <h4 class="config-card__title">{{ config.name }}</h4>
                    <p class="config-card__subtitle">{{ config.base_url }}</p>
                  </div>

                  <div class="config-card__badges">
                    <span v-if="config.id === activeConfigId" class="badge badge--strong">
                      {{ managerStrings.activeBadgeLabel }}
                    </span>
                    <span v-if="config.id === draftId" class="badge">
                      {{ managerStrings.selectedBadgeLabel }}
                    </span>
                  </div>
                </div>

                <div class="config-card__tags">
                  <span class="tag">{{ managerStrings.providerOptionLabel }}</span>
                  <span class="tag">{{ config.model }}</span>
                </div>

                <dl class="meta-grid">
                  <div>
                    <dt>{{ managerStrings.apiKeyMetaLabel }}</dt>
                    <dd>{{ maskApiKey(config.api_key) }}</dd>
                  </div>
                  <div>
                    <dt>{{ managerStrings.modelMetaLabel }}</dt>
                    <dd>{{ config.model }}</dd>
                  </div>
                </dl>

                <div class="config-card__actions">
                  <button class="btn btn--ghost btn--small" type="button" @click="beginEdit(config)">
                    {{ managerStrings.editLabel }}
                  </button>
                  <button
                    class="btn btn--ghost btn--small"
                    :disabled="rowBusyKey !== null"
                    type="button"
                    @click="handleTest(toModelConfigInput(config), config.id)"
                  >
                    {{ isRowBusy('test', config.id) ? managerStrings.testingMessage : managerStrings.testLabel }}
                  </button>
                  <button
                    class="btn btn--ghost btn--small"
                    :disabled="rowBusyKey !== null"
                    type="button"
                    @click="handleFetchModels(toModelConfigInput(config), config.id)"
                  >
                    {{ isRowBusy('fetch', config.id) ? managerStrings.fetchingMessage : managerStrings.fetchLabel }}
                  </button>
                  <button
                    class="btn btn--secondary btn--small"
                    :disabled="config.id === activeConfigId || rowBusyKey !== null"
                    type="button"
                    @click="handleSetActive(config)"
                  >
                    {{ isRowBusy('active', config.id) ? managerStrings.savingMessage : managerStrings.setActiveLabel }}
                  </button>
                  <button
                    class="btn btn--danger btn--small"
                    :disabled="rowBusyKey !== null"
                    type="button"
                    @click="handleDelete(config)"
                  >
                    {{ isRowBusy('delete', config.id) ? managerStrings.savingMessage : managerStrings.deleteLabel }}
                  </button>
                </div>
              </article>
            </div>

            <div v-else class="empty-state">
              <h4>{{ managerStrings.emptyTitle }}</h4>
              <p>{{ managerStrings.emptyDescription }}</p>
            </div>
          </section>

          <section class="panel panel--soft panel--editor">
            <div class="panel__header">
              <div>
                <p class="section-kicker">{{ managerStrings.providerOptionLabel }}</p>
                <h3 class="section-title">{{ formTitle }}</h3>
                <p class="section-subtitle">{{ managerStrings.formHint }}</p>
              </div>
            </div>

            <div v-if="status" class="message-banner" :class="`message-banner--${status.tone}`">
              <p>{{ status.message }}</p>
            </div>

            <form class="form-grid" @submit.prevent="handleSave">
              <label class="form-field">
                <span>{{ managerStrings.providerLabel }}</span>
                <input class="field-control" :value="managerStrings.providerOptionLabel" readonly type="text" />
              </label>

              <label class="form-field">
                <span>{{ managerStrings.nameLabel }}</span>
                <input
                  v-model="draft.name"
                  class="field-control"
                  :placeholder="managerStrings.nameLabel"
                  type="text"
                  @input="clearValidation('name')"
                />
                <small v-if="validationErrors.name" class="field-error">{{ validationErrors.name }}</small>
              </label>

              <label class="form-field">
                <span>{{ managerStrings.baseUrlLabel }}</span>
                <input
                  v-model="draft.base_url"
                  class="field-control"
                  :placeholder="managerStrings.baseUrlPlaceholder"
                  type="url"
                  @input="clearValidation('base_url')"
                />
                <small v-if="validationErrors.base_url" class="field-error">{{ validationErrors.base_url }}</small>
              </label>

              <label class="form-field">
                <span>{{ managerStrings.apiKeyLabel }}</span>
                <input
                  v-model="draft.api_key"
                  class="field-control"
                  :placeholder="managerStrings.apiKeyPlaceholder"
                  type="password"
                  @input="clearValidation('api_key')"
                />
                <small v-if="validationErrors.api_key" class="field-error">{{ validationErrors.api_key }}</small>
              </label>

              <label class="form-field">
                <span>{{ managerStrings.modelLabel }}</span>
                <input
                  v-model="draft.model"
                  class="field-control"
                  :list="modelOptionListId"
                  :placeholder="managerStrings.modelPlaceholder"
                  type="text"
                  @input="clearValidation('model')"
                />
                <datalist :id="modelOptionListId">
                  <option v-for="option in modelOptions" :key="option.id" :value="option.id" />
                </datalist>
                <small v-if="validationErrors.model" class="field-error">{{ validationErrors.model }}</small>
                <small v-else-if="modelOptions.length > 0" class="field-hint">
                  {{ managerStrings.fetchedModelsLabel(modelOptions.length) }}
                </small>
              </label>

              <div class="form-actions">
                <button class="btn btn--ghost" :disabled="busyAction !== null" type="button" @click="handleTest(draft)">
                  {{ busyAction === 'testing' ? managerStrings.testingMessage : managerStrings.testLabel }}
                </button>
                <button class="btn btn--ghost" :disabled="busyAction !== null" type="button" @click="handleFetchModels(draft)">
                  {{ busyAction === 'fetching' ? managerStrings.fetchingMessage : managerStrings.fetchLabel }}
                </button>
                <button class="btn btn--secondary" :disabled="busyAction !== null" type="button" @click="resetDraft">
                  {{ managerStrings.cancelLabel }}
                </button>
                <button class="btn btn--primary" :disabled="busyAction !== null" type="submit">
                  {{ busyAction === 'saving' ? managerStrings.savingMessage : managerStrings.saveLabel }}
                </button>
              </div>
            </form>
          </section>
        </div>
      </section>
    </div>
  </Teleport>
</template>
