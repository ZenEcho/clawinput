export type ModelProviderType = 'openai_compatible'

export type ModelConfig = {
  id: string
  name: string
  provider_type: ModelProviderType
  base_url: string
  api_key: string
  model: string
  enabled: boolean
  created_at: string
  updated_at: string
}

export type ModelConfigInput = {
  name: string
  provider_type: ModelProviderType
  base_url: string
  api_key: string
  model: string
  enabled: boolean
}

export type ModelConfigUpdateInput = {
  id: string
  config: ModelConfigInput
}

export type ModelTestResult = {
  success: boolean
  message: string
  latency_ms: number | null
  detected_models_count: number | null
}

export type RemoteModelInfo = {
  id: string
  owned_by: string | null
  object: string | null
}

export type ModelListResponse = {
  models: RemoteModelInfo[]
}

export type ModelValidationErrors = Partial<Record<'name' | 'base_url' | 'api_key' | 'model', string>>

export const DEFAULT_MODEL_CONFIG_INPUT: ModelConfigInput = {
  name: '',
  provider_type: 'openai_compatible',
  base_url: '',
  api_key: '',
  model: '',
  enabled: true,
}

export function toModelConfigInput(config?: ModelConfig | null): ModelConfigInput {
  if (!config) {
    return { ...DEFAULT_MODEL_CONFIG_INPUT }
  }

  return {
    name: config.name,
    provider_type: config.provider_type,
    base_url: config.base_url,
    api_key: config.api_key,
    model: config.model,
    enabled: config.enabled,
  }
}

export function maskApiKey(apiKey: string): string {
  const trimmed = apiKey.trim()
  if (!trimmed) {
    return ''
  }

  if (trimmed.length <= 8) {
    return `${trimmed.slice(0, 2)}${'*'.repeat(Math.max(trimmed.length - 4, 1))}${trimmed.slice(-2)}`
  }

  return `${trimmed.slice(0, 4)}${'*'.repeat(Math.max(trimmed.length - 8, 4))}${trimmed.slice(-4)}`
}

export function formatProviderLabel(providerType: ModelProviderType): string {
  switch (providerType) {
    case 'openai_compatible':
      return 'OpenAI Compatible'
    default:
      return providerType
  }
}
