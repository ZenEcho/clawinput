import type { AssistantResult } from './assistant'

export type SuggestionAction = {
  id: string
  label: string
  prompt: string
}

export type SuggestionResult = AssistantResult

export type CaptureSource = 'selection' | 'clipboard' | 'lastInput' | 'history' | 'provided' | 'empty'

export type ForegroundAppInfo = {
  windowTitle: string
  executableName: string | null
  executablePath: string | null
  heuristicCategory: string | null
  matchedRuleId: string | null
}

export type SuggestionOpenPayload = {
  sourceText: string
  lastAction: string
  captureSource: CaptureSource
  appInfo: ForegroundAppInfo | null
  autoTriggered: boolean
}

export function resolveSuggestionActionId(
  preferredActionId: string | null | undefined,
  actions: SuggestionAction[],
): string | null {
  if (!actions.length) {
    return null
  }

  if (preferredActionId && actions.some((action) => action.id === preferredActionId)) {
    return preferredActionId
  }

  return actions[0].id
}
