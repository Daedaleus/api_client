/// <reference types="vitest/config" />
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { svelteTesting } from '@testing-library/svelte/vite';
import { defineConfig } from 'vite';

// Dev server and build for the Tauri window; Vitest uses the same config.
export default defineConfig({
  plugins: [svelte(), svelteTesting()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    // Shared with Rust: the translation file and the preview of dynamic values.
    fs: { allow: ['.', '../../locales', '../../crates/cdog_interchange/src/export/playwright'] },
  },
  build: {
    target: 'es2022',
    outDir: 'dist',
    emptyOutDir: true,
    // License texts of the bundled packages, shipped with the installers.
    license: { fileName: 'third-party-frontend.md' },
  },
  test: {
    environment: 'jsdom',
    setupFiles: ['./src/test-setup.ts'],
    include: ['src/**/*.test.ts'],
    coverage: {
      provider: 'v8',
      include: ['src/lib/**/*.ts'],
      // tauri.ts only forwards to the Tauri API; bindings.ts is generated.
      exclude: [
        'src/lib/**/*.test.ts',
        'src/lib/tauri.ts',
        'src/lib/types.ts',
        'src/lib/bindings.ts',
      ],
      thresholds: { lines: 90 },
    },
  },
});
