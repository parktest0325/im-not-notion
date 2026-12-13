import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// https://vitejs.dev/config/
export default defineConfig(async () => ({
  base: '',
  plugins: [svelte()],
  build: {
    rollupOptions: {
      output: {
        // Keep the editor's shared runtime separate from language packs loaded on demand.
        manualChunks: {
          "editor-view": ["@codemirror/state", "@codemirror/view"],
          "editor-markdown": ["@codemirror/lang-markdown", "@codemirror/language", "@codemirror/search", "@codemirror/commands"],
        },
      },
    },
  },

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 5573,
    strictPort: true,
    watch: {
      // 3. tell vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
}));
