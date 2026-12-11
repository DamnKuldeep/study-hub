import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// https://vite.dev/config/
export default defineConfig({
  plugins: [react()],
  // Prepare these at start, so opening a Markdown file never makes the dev server reload the window.
  optimizeDeps: { include: ['marked', 'dompurify'] },
})
