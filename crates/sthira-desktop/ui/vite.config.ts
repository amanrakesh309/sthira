import { fileURLToPath } from 'node:url'
import { readFileSync } from 'node:fs'
import { defineConfig, searchForWorkspaceRoot } from 'vite'
import react from '@vitejs/plugin-react'

// Vite 6 checks raw transform IDs before removing ?raw. Allow both forms of these
// public documents and the shared template catalog, without exposing the repository root.
const offlineDocuments = ['../../../docs/user-guide.md', '../../../CHANGELOG.md', '../../sthira-core/src/models/template_examples.json'].flatMap(file => {
  const path = fileURLToPath(new URL(file, import.meta.url));
  return [path, `${path}?raw`];
});

// https://vitejs.dev/config/
// restarted for tailwind config: 1
export default defineConfig({
  plugins: [
    {
      name: 'sthira-appearance-prepaint',
      transformIndexHtml: {
        order: 'pre',
        handler: (html) => html.replace('<!-- sthira-appearance-prepaint -->',
          `<script id="sthira-appearance-init">${readFileSync(new URL('./src/context/appearance-preferences.js', import.meta.url), 'utf8')}</script>`),
      },
    },
    react(),
  ],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    // Offline Help imports selected, versioned feature guides at build time.
    fs: { allow: [searchForWorkspaceRoot(process.cwd()), fileURLToPath(new URL('../../../docs/features', import.meta.url)), ...offlineDocuments] },
  },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
  }
})
