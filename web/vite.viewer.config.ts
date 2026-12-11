// The ID viewer as a library for Lunadesk (viewer/index.ts). Build:
//   npm run build:viewer   (first the WASM: npm run build:id-wasm)
import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

export default defineConfig({
  plugins: [react()],
  define: { __APP_VERSION__: JSON.stringify('') , 'import.meta.env.DEV': 'false' },
  build: {
    outDir: 'dist-viewer',
    emptyOutDir: true,
    cssCodeSplit: false,
    sourcemap: false,
    lib: { entry: 'viewer/index.ts', formats: ['es'], fileName: () => 'lunaris-viewer.js', cssFileName: 'lunaris-viewer' },
    rollupOptions: { external: ['react', 'react-dom', 'react/jsx-runtime', 'react-dom/client'] },
  },
})
