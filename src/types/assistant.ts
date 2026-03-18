export type AssistantAction = {
  id: string
  label: string
  prompt: string
}

export type AssistantResult = {
  text: string
  label: string | null
}

export type AssistantSettings = {
  provider: string
  model: string
  timeout_ms: number
  max_results: number
  restore_clipboard: boolean
  remember_last_action: boolean
  suggestion_auto_trigger: boolean
  suggestion_pause_ms: number
}

export type AssistantHistoryEntry = {
  timestamp: number
  input_text: string
  action_id: string
  results: AssistantResult[]
}

export type AssistantBootstrap = {
  settings: AssistantSettings
  history: AssistantHistoryEntry[]
  lastAction: string
  lastSuggestionAction: string
}

export type OpenPayload = {
  input: string
  lastAction: string
}

export function resolveActionId(preferredActionId: string | null | undefined, actions: AssistantAction[]): string | null {
  if (!actions.length) {
    return null
  }

  if (preferredActionId && actions.some((action) => action.id === preferredActionId)) {
    return preferredActionId
  }

  return actions[0].id
}
