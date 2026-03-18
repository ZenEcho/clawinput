import { defineConfig, presetWind3 } from 'unocss'
import transformerVariantGroup from '@unocss/transformer-variant-group'

export default defineConfig({
  presets: [presetWind3()],
  transformers: [transformerVariantGroup()],
  theme: {
    fontFamily: {
      sans: 'var(--font-ui)',
      display: 'var(--font-display)',
    },
  },
})
