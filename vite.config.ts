import { defineConfig } from 'vitest/config';
import react from '@vitejs/plugin-react';

export default defineConfig({
  root: 'app',
  cacheDir: '../node_modules/.vite', // a node_modules inside app/ would make npm take app/ for a project of its own
  plugins: [react()],
  clearScreen: false,
  server: { port: Number(process.env.PORT ?? 1437), strictPort: true, host: '127.0.0.1' },
  build: { target: 'es2022', outDir: '../dist', emptyOutDir: true, rollupOptions: { input: ['app/index.html', 'app/panel.html'] } },
});
