import type { ThemeMode } from '../theme/theme'

export type Locale = 'en' | 'zh-CN'

export const SUPPORTED_LOCALES: Locale[] = ['en', 'zh-CN']

export type TranslationMessages = {
  app: {
    eyebrow: string
    title: string
    subtitle: string
    openHint: string
    closeHint: string
  }
  overview: {
    title: string
    subtitle: string
    modelMetricLabel: string
    actionMetricLabel: string
    historyMetricLabel: string
    themeMetricLabel: string
    localeMetricLabel: string
    metricValueEmpty: string
    currentFlowLabel: string
    noFlowDescription: string
    flowDescription: (actionLabel: string) => string
  }
  controls: {
    settingsTitle: string
    settingsDescription: string
    languageLabel: string
    languageDescription: string
    themeLabel: string
    themeDescription: string
    appliedThemeLabel: string
    windowShortcutsLabel: string
    languages: Record<Locale, string>
    themes: Record<ThemeMode, string>
  }
  models: {
    selectorLabel: string
    emptyLabel: string
    manageLabel: string
    noActiveTitle: string
    noActiveDescription: string
    noActiveStatus: string
    noActiveHelper: string
    providerType: (provider: 'openai_compatible') => string
    connectionCount: (count: number) => string
  }
  modelManager: {
    title: string
    description: string
    closeLabel: string
    createLabel: string
    emptyTitle: string
    emptyDescription: string
    listTitle: string
    listDescription: string
    formTitleCreate: string
    formTitleEdit: string
    cancelLabel: string
    saveLabel: string
    editLabel: string
    deleteLabel: string
    testLabel: string
    fetchLabel: string
    setActiveLabel: string
    activeBadgeLabel: string
    selectedBadgeLabel: string
    providerLabel: string
    nameLabel: string
    baseUrlLabel: string
    apiKeyLabel: string
    modelLabel: string
    baseUrlPlaceholder: string
    apiKeyPlaceholder: string
    modelPlaceholder: string
    providerOptionLabel: string
    formHint: string
    fetchedModelsLabel: (count: number) => string
    confirmDelete: (name: string) => string
    createdMessage: (name: string) => string
    updatedMessage: (name: string) => string
    deletedMessage: (name: string) => string
    activeMessage: (name: string) => string
    editStatusMessage: string
    providerMetaLabel: string
    baseUrlMetaLabel: string
    modelMetaLabel: string
    apiKeyMetaLabel: string
    nameRequiredMessage: string
    baseUrlRequiredMessage: string
    apiKeyRequiredMessage: string
    modelRequiredMessage: string
    loadingMessage: string
    testingMessage: string
    fetchingMessage: string
    savingMessage: string
  }
  input: {
    title: string
    subtitle: string
    label: string
    placeholder: string
    primaryButton: (actionLabel: string) => string
    charCount: (count: number) => string
    lineCount: (count: number) => string
    activeActionLabel: string
    emptyAction: string
    helperLabel: string
  }
  actions: {
    title: string
    subtitle: string
    chooseLabel: string
    pending: string
    defaultHint: string
    emptyTitle: string
    emptyDescription: string
    unavailable: string
    rerunHint: (actionLabel: string) => string
  }
  results: {
    title: string
    subtitle: string
    emptyTitle: string
    emptyDescription: string
    emptyCount: string
    count: (count: number) => string
    option: (index: number) => string
    replace: string
    copy: string
  }
  history: {
    title: string
    subtitle: string
    emptyTitle: string
    emptyDescription: string
    latestOutputLabel: string
    resultFallback: string
    useAgain: string
    clear: string
    count: (count: number) => string
    latestLabel: string
    footerHint: string
  }
  suggestion: {
    title: string
    subtitle: string
    sourceLabel: string
    actionHeading: string
    emptyTitle: string
    emptyDescription: string
    loading: string
    accept: string
    copy: string
    openAssistant: string
    shortcuts: string
    defaultHint: string
    selectionHint: (index: number, count: number) => string
    autoTriggerBadge: string
    appCategory: (label: string) => string
    captureSources: {
      selection: string
      clipboard: string
      lastInput: string
      history: string
      provided: string
      empty: string
    }
    status: {
      idle: string
      captured: string
      emptySource: string
      loading: string
      ready: string
      noSuggestions: string
      copied: string
      accepted: string
      genericError: string
    }
  }
  status: {
    idle: string
    selectionCaptured: string
    clipboardFallback: string
    emptyInput: string
    processing: string
    resultsReady: string
    noSuggestions: string
    copied: string
    pasted: string
    historyLoaded: string
    historyCleared: string
    genericError: string
  }
}

export const messages: Record<Locale, TranslationMessages> = {
  en: {
    app: {
      eyebrow: 'ClawInput',
      title: 'Writing Command Center',
      subtitle: 'Keep the main writing flow on the canvas, and move support controls into a quieter side rail.',
      openHint: 'Alt + Space captures text',
      closeHint: 'Esc closes the window',
    },
    overview: {
      title: 'Session overview',
      subtitle: 'Primary content stays large and immediate. Supporting decisions stay nearby without competing for attention.',
      modelMetricLabel: 'Active model',
      actionMetricLabel: 'Selected action',
      historyMetricLabel: 'History',
      themeMetricLabel: 'Theme',
      localeMetricLabel: 'Language',
      metricValueEmpty: 'Not configured',
      currentFlowLabel: 'Current flow',
      noFlowDescription: 'Choose one action to turn the main run button into a clear primary step.',
      flowDescription: (actionLabel) => `The primary run button is currently wired to ${actionLabel}.`,
    },
    controls: {
      settingsTitle: 'Language and appearance',
      settingsDescription: 'Custom mode is the default palette. Switch to light or dark whenever the environment changes.',
      languageLabel: 'Language',
      languageDescription: 'Switch UI copy instantly without interrupting the current writing task.',
      themeLabel: 'Theme',
      themeDescription: 'Custom keeps the branded palette, while light and dark focus on clarity in bright or dim spaces.',
      appliedThemeLabel: 'Applied mode',
      windowShortcutsLabel: 'Shortcuts',
      languages: {
        en: 'English',
        'zh-CN': 'Simplified Chinese',
      },
      themes: {
        custom: 'Custom',
        light: 'Light',
        dark: 'Dark',
      },
    },
    models: {
      selectorLabel: 'Active model',
      emptyLabel: 'No model selected',
      manageLabel: 'Model studio',
      noActiveTitle: 'No model configured',
      noActiveDescription: 'Add and activate one remote model connection before running assistant or suggestion actions.',
      noActiveStatus: 'No active model. Add one remote connection and set it active first.',
      noActiveHelper: 'The UI stays usable, but the primary AI actions remain disabled until one model is active.',
      providerType: () => 'OpenAI Compatible',
      connectionCount: (count) => `${count} saved connection${count === 1 ? '' : 's'}`,
    },
    modelManager: {
      title: 'Model studio',
      description: 'Create, test, fetch, and activate OpenAI-compatible connections without leaving the workspace.',
      closeLabel: 'Close',
      createLabel: 'New connection',
      emptyTitle: 'No saved connections',
      emptyDescription: 'Create the first remote model connection to unlock assistant actions.',
      listTitle: 'Saved connections',
      listDescription: 'Each connection stores one base URL, API key, and model target.',
      formTitleCreate: 'Create connection',
      formTitleEdit: 'Edit connection',
      cancelLabel: 'Reset',
      saveLabel: 'Save',
      editLabel: 'Edit',
      deleteLabel: 'Delete',
      testLabel: 'Test connection',
      fetchLabel: 'Fetch models',
      setActiveLabel: 'Set active',
      activeBadgeLabel: 'Active',
      selectedBadgeLabel: 'Editing',
      providerLabel: 'Provider',
      nameLabel: 'Connection name',
      baseUrlLabel: 'Base URL',
      apiKeyLabel: 'API key',
      modelLabel: 'Model',
      baseUrlPlaceholder: 'https://api.openai.com/v1',
      apiKeyPlaceholder: 'Paste the API key for this endpoint',
      modelPlaceholder: 'Select a fetched model or type one manually',
      providerOptionLabel: 'OpenAI Compatible',
      formHint: 'Fetch the model list first when available, then adjust the model name manually if needed.',
      fetchedModelsLabel: (count) => `${count} fetched model${count === 1 ? '' : 's'} available in the input suggestions.`,
      confirmDelete: (name) => `Delete "${name}"? This cannot be undone.`,
      createdMessage: (name) => `${name} was created.`,
      updatedMessage: (name) => `${name} was updated.`,
      deletedMessage: (name) => `${name} was deleted.`,
      activeMessage: (name) => `${name} is now the active connection.`,
      editStatusMessage: 'Editing an existing connection. Replace the API key only when it has changed.',
      providerMetaLabel: 'Provider',
      baseUrlMetaLabel: 'Base URL',
      modelMetaLabel: 'Model',
      apiKeyMetaLabel: 'API key',
      nameRequiredMessage: 'Connection name is required.',
      baseUrlRequiredMessage: 'Base URL is required.',
      apiKeyRequiredMessage: 'API key is required.',
      modelRequiredMessage: 'Model is required.',
      loadingMessage: 'Create a new connection or choose one saved connection to edit.',
      testingMessage: 'Testing connection...',
      fetchingMessage: 'Fetching models...',
      savingMessage: 'Saving...',
    },
    input: {
      title: 'Source canvas',
      subtitle: 'Review or edit the captured text, then use one primary button to run the selected action.',
      label: 'Captured text',
      placeholder: 'Selected text or clipboard fallback will appear here. You can refine it before sending it to the model.',
      primaryButton: (actionLabel) => `Run ${actionLabel}`,
      charCount: (count) => `${count} chars`,
      lineCount: (count) => `${count} lines`,
      activeActionLabel: 'Primary action',
      emptyAction: 'Choose an action first',
      helperLabel: 'Ctrl + Enter runs the selected action.',
    },
    actions: {
      title: 'Action library',
      subtitle: 'Select one transformation. The canvas button becomes the main action for the current session.',
      chooseLabel: 'Select',
      pending: 'Running...',
      defaultHint: 'Pick one action to define the primary run button.',
      emptyTitle: 'No actions configured',
      emptyDescription: 'Add at least one action in actions.json so the assistant has something to run.',
      unavailable: 'Unable to load actions.',
      rerunHint: (actionLabel) => `Ctrl + Enter reruns ${actionLabel}.`,
    },
    results: {
      title: 'Result stack',
      subtitle: 'Compare generated options side by side in one surface, then copy or replace from there.',
      emptyTitle: 'No results yet',
      emptyDescription: 'Run the selected action to generate options you can copy or send back to the active app.',
      emptyCount: 'Waiting',
      count: (count) => `${count} result${count === 1 ? '' : 's'}`,
      option: (index) => `Option ${index}`,
      replace: 'Replace',
      copy: 'Copy',
    },
    history: {
      title: 'Recent runs',
      subtitle: 'Bring back a previous request without recapturing or retyping the source text.',
      emptyTitle: 'History is empty',
      emptyDescription: 'Successful runs will appear here for quick reuse.',
      latestOutputLabel: 'Latest output',
      resultFallback: 'No stored preview.',
      useAgain: 'Restore',
      clear: 'Clear history',
      count: (count) => `${count} saved run${count === 1 ? '' : 's'}`,
      latestLabel: 'Latest run',
      footerHint: 'Restoring a run brings back its source text, selected action, and generated results.',
    },
    suggestion: {
      title: 'ClawInput',
      subtitle: 'Quick suggestions',
      sourceLabel: 'Source preview',
      actionHeading: 'Suggestion action',
      emptyTitle: 'No suggestions yet',
      emptyDescription: 'Press Alt + ] in another app or open suggestion mode here to generate quick rewrites.',
      loading: 'Running...',
      accept: 'Accept',
      copy: 'Copy',
      openAssistant: 'Open full assistant',
      shortcuts: 'Enter accepts, Tab cycles, Esc dismisses, Ctrl + Enter opens the full assistant.',
      defaultHint: 'Choose a suggestion action to generate 1 to 3 quick rewrites.',
      selectionHint: (index, count) => `Selected suggestion ${index} of ${count}.`,
      autoTriggerBadge: 'Auto',
      appCategory: (label) => `App: ${label}`,
      captureSources: {
        selection: 'Selection',
        clipboard: 'Clipboard fallback',
        lastInput: 'Last input fallback',
        history: 'History fallback',
        provided: 'Assistant handoff',
        empty: 'No text captured',
      },
      status: {
        idle: 'Press Alt + ] to open quick suggestions.',
        captured: 'Source captured. Suggestions are on the way.',
        emptySource: 'No source text was found. Select text, copy context, or use the assistant first.',
        loading: 'Generating suggestions...',
        ready: 'Suggestions ready.',
        noSuggestions: 'No suggestions were returned.',
        copied: 'Suggestion copied to the clipboard.',
        accepted: 'Suggestion pasted into the active app.',
        genericError: 'Something went wrong while generating suggestions.',
      },
    },
    status: {
      idle: 'Capture some text to begin.',
      selectionCaptured: 'Selection captured. Choose the action you want to run.',
      clipboardFallback: 'Clipboard fallback loaded. Review it and run the selected action.',
      emptyInput: 'Add or capture some text first.',
      processing: 'Processing...',
      resultsReady: 'Results are ready.',
      noSuggestions: 'The model returned no options.',
      copied: 'Copied to the clipboard.',
      pasted: 'Result pasted into the active app.',
      historyLoaded: 'A previous run was restored into the workspace.',
      historyCleared: 'History cleared.',
      genericError: 'Something went wrong.',
    },
  },
  'zh-CN': {
    app: {
      eyebrow: 'ClawInput',
      title: '写作指挥台',
      subtitle: '把主要写作流程放在主画布，把辅助控制收进更安静的侧边栏，让主次关系一眼就清楚。',
      openHint: 'Alt + Space 抓取文本',
      closeHint: 'Esc 关闭窗口',
    },
    overview: {
      title: '当前会话概览',
      subtitle: '主内容保持足够醒目，辅助设置贴近但不抢焦点，让界面层级更稳定。',
      modelMetricLabel: '当前模型',
      actionMetricLabel: '已选操作',
      historyMetricLabel: '历史记录',
      themeMetricLabel: '主题',
      localeMetricLabel: '语言',
      metricValueEmpty: '未配置',
      currentFlowLabel: '当前流程',
      noFlowDescription: '先选择一个操作，主按钮才会变成明确的第一步。',
      flowDescription: (actionLabel) => `当前主按钮会执行“${actionLabel}”。`,
    },
    controls: {
      settingsTitle: '语言与外观',
      settingsDescription: '默认使用自定主题；也可以随时切换到浅色或深色模式。',
      languageLabel: '语言',
      languageDescription: '即时切换界面文案，不影响当前写作任务。',
      themeLabel: '主题',
      themeDescription: '自定模式保留品牌化配色，浅色和深色则更强调不同光线环境下的可读性。',
      appliedThemeLabel: '当前模式',
      windowShortcutsLabel: '快捷键',
      languages: {
        en: 'English',
        'zh-CN': '简体中文',
      },
      themes: {
        custom: '自定',
        light: '浅色',
        dark: '深色',
      },
    },
    models: {
      selectorLabel: '当前模型',
      emptyLabel: '尚未选择模型',
      manageLabel: '模型工作台',
      noActiveTitle: '尚未配置模型',
      noActiveDescription: '请先添加并激活一个远程模型连接，然后再执行助手或建议操作。',
      noActiveStatus: '当前没有生效模型。请先添加远程连接并设为当前。',
      noActiveHelper: '界面仍可使用，但在没有生效模型前，主要 AI 操作会保持禁用。',
      providerType: () => 'OpenAI 兼容',
      connectionCount: (count) => `已保存 ${count} 个连接`,
    },
    modelManager: {
      title: '模型工作台',
      description: '在不离开当前工作区的情况下，新建、测试、拉取并激活 OpenAI 兼容连接。',
      closeLabel: '关闭',
      createLabel: '新建连接',
      emptyTitle: '还没有保存的连接',
      emptyDescription: '先创建第一个远程模型连接，助手功能才会启用。',
      listTitle: '已保存连接',
      listDescription: '每个连接保存一个基础地址、API Key 和模型目标。',
      formTitleCreate: '创建连接',
      formTitleEdit: '编辑连接',
      cancelLabel: '重置',
      saveLabel: '保存',
      editLabel: '编辑',
      deleteLabel: '删除',
      testLabel: '测试连接',
      fetchLabel: '拉取模型',
      setActiveLabel: '设为当前',
      activeBadgeLabel: '当前',
      selectedBadgeLabel: '编辑中',
      providerLabel: '提供方',
      nameLabel: '连接名称',
      baseUrlLabel: '基础地址',
      apiKeyLabel: 'API Key',
      modelLabel: '模型',
      baseUrlPlaceholder: 'https://api.openai.com/v1',
      apiKeyPlaceholder: '粘贴该接口对应的 API Key',
      modelPlaceholder: '从已拉取模型中选择，或手动输入',
      providerOptionLabel: 'OpenAI 兼容',
      formHint: '建议先拉取模型列表；如果需要，也可以继续手动修改模型名称。',
      fetchedModelsLabel: (count) => `已获取 ${count} 个模型，可在输入建议中直接选择。`,
      confirmDelete: (name) => `确认删除“${name}”吗？此操作不可撤销。`,
      createdMessage: (name) => `已创建 ${name}。`,
      updatedMessage: (name) => `已更新 ${name}。`,
      deletedMessage: (name) => `已删除 ${name}。`,
      activeMessage: (name) => `${name} 已设为当前连接。`,
      editStatusMessage: '正在编辑现有连接。只有 API Key 变更时才需要替换。',
      providerMetaLabel: '提供方',
      baseUrlMetaLabel: '基础地址',
      modelMetaLabel: '模型',
      apiKeyMetaLabel: 'API Key',
      nameRequiredMessage: '请输入连接名称。',
      baseUrlRequiredMessage: '请输入基础地址。',
      apiKeyRequiredMessage: '请输入 API Key。',
      modelRequiredMessage: '请输入模型名称。',
      loadingMessage: '可以创建新连接，或从左侧选择一个已保存连接进行编辑。',
      testingMessage: '正在测试连接...',
      fetchingMessage: '正在拉取模型...',
      savingMessage: '正在保存...',
    },
    input: {
      title: '源文本画布',
      subtitle: '先检查或编辑抓取到的文本，再用一个明确的主按钮执行当前选中的操作。',
      label: '捕获文本',
      placeholder: '这里会显示选中文本或剪贴板回退内容。你可以先整理文本，再发送给模型。',
      primaryButton: (actionLabel) => `执行 ${actionLabel}`,
      charCount: (count) => `${count} 字符`,
      lineCount: (count) => `${count} 行`,
      activeActionLabel: '主操作',
      emptyAction: '请先选择操作',
      helperLabel: '按 Ctrl + Enter 可直接执行当前操作。',
    },
    actions: {
      title: '操作库',
      subtitle: '先选一个处理方式，主画布里的按钮就会成为本次会话最明确的主操作。',
      chooseLabel: '选择',
      pending: '执行中...',
      defaultHint: '先选择一个操作，主执行按钮才会生效。',
      emptyTitle: '没有可用操作',
      emptyDescription: '请先在 actions.json 中添加至少一个操作。',
      unavailable: '无法加载操作列表。',
      rerunHint: (actionLabel) => `按 Ctrl + Enter 将再次执行“${actionLabel}”。`,
    },
    results: {
      title: '结果栈',
      subtitle: '所有候选结果集中在同一块区域里，方便对比、复制或直接替换回原应用。',
      emptyTitle: '还没有结果',
      emptyDescription: '执行当前操作后，这里会生成可复制或可替换的候选内容。',
      emptyCount: '等待中',
      count: (count) => `${count} 个结果`,
      option: (index) => `方案 ${index}`,
      replace: '替换',
      copy: '复制',
    },
    history: {
      title: '最近执行',
      subtitle: '无需重新抓取文本，也能快速恢复之前的一次成功执行。',
      emptyTitle: '历史记录为空',
      emptyDescription: '成功执行后的记录会显示在这里，方便快速复用。',
      latestOutputLabel: '最近输出',
      resultFallback: '没有可显示的预览。',
      useAgain: '恢复',
      clear: '清空历史',
      count: (count) => `已保存 ${count} 次`,
      latestLabel: '最近一次',
      footerHint: '恢复记录会一并带回当时的源文本、所选操作和生成结果。',
    },
    suggestion: {
      title: 'ClawInput',
      subtitle: '快速建议',
      sourceLabel: '来源预览',
      actionHeading: '建议操作',
      emptyTitle: '还没有建议',
      emptyDescription: '在其他应用中按 Alt + ]，或从这里打开建议模式，即可快速生成改写候选。',
      loading: '执行中...',
      accept: '接受',
      copy: '复制',
      openAssistant: '打开完整助手',
      shortcuts: 'Enter 接受，Tab 切换，Esc 关闭，Ctrl + Enter 打开完整助手。',
      defaultHint: '选择一个建议操作，快速生成 1 到 3 条改写结果。',
      selectionHint: (index, count) => `当前选中第 ${index} 条，共 ${count} 条建议。`,
      autoTriggerBadge: '自动',
      appCategory: (label) => `应用：${label}`,
      captureSources: {
        selection: '选中文本',
        clipboard: '剪贴板回退',
        lastInput: '最近输入回退',
        history: '历史记录回退',
        provided: '助手传入',
        empty: '未捕获到文本',
      },
      status: {
        idle: '按 Alt + ] 打开快速建议。',
        captured: '已捕获来源，建议正在生成。',
        emptySource: '没有找到可用文本。请先选中文本、复制上下文，或先使用一次完整助手。',
        loading: '正在生成建议...',
        ready: '建议已准备好。',
        noSuggestions: '没有返回建议结果。',
        copied: '建议已复制到剪贴板。',
        accepted: '建议已粘贴回当前应用。',
        genericError: '生成建议时出现问题。',
      },
    },
    status: {
      idle: '先抓取一段文本，再开始处理。',
      selectionCaptured: '已捕获选中文本，请选择并执行操作。',
      clipboardFallback: '已加载剪贴板回退内容，请确认后执行当前操作。',
      emptyInput: '请先输入文本或重新抓取内容。',
      processing: '处理中...',
      resultsReady: '结果已准备好。',
      noSuggestions: '模型没有返回候选结果。',
      copied: '已复制到剪贴板。',
      pasted: '结果已粘贴回当前应用。',
      historyLoaded: '已将历史记录恢复到当前工作区。',
      historyCleared: '历史记录已清空。',
      genericError: '发生了一些问题。',
    },
  },
}

export function isLocale(value: string): value is Locale {
  return SUPPORTED_LOCALES.includes(value as Locale)
}
