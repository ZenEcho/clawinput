import { createApp, h } from 'vue'
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
import App from '@/App.vue'
import SuggestionApp from '@/SuggestionApp.vue'
import '@unocss/reset/tailwind.css'
import 'uno.css'
import '@/styles.css'

const currentWindow = getCurrentWebviewWindow()
const rootComponent = currentWindow.label === 'suggestion' ? SuggestionApp : App

createApp({
  render: () => h(rootComponent),
}).mount('#root')
