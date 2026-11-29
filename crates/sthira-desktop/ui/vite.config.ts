import { fileURLToPath } from 'node:url'
import { defineConfig, searchForWorkspaceRoot } from 'vite'
import react from '@vitejs/plugin-react'

// Vite 6 checks raw transform IDs before removing ?raw. Allow both forms of these
// two public documents rather than exposing the repository root to the dev server.
const offlineDocuments = ['../../../docs/user-guide.md', '../../../CHANGELOG.md'].flatMap(file => {
  const path = fileURLToPath(new URL(file, import.meta.url));
  return [path, `${path}?raw`];
});

// https://vitejs.dev/config/
// restarted for tailwind config: 1
export default defineConfig({
  plugins: [react()],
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
