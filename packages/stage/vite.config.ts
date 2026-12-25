import { resolve } from "node:path";
import { defineConfig } from "vitest/config";

// Tauri expects a fixed dev port (see apps/stage/src-tauri/tauri.conf.json).
export default defineConfig({
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: {
    target: "es2022",
    chunkSizeWarningLimit: 1200,
    // Two pages: the transparent Stage (index.html) and the ordinary Chat window (companion.html).
    rollupOptions: {
      input: {
        stage: resolve(__dirname, "index.html"),
        companion: resolve(__dirname, "companion.html"),
      },
    },
  },
  test: { environment: "node", include: ["src/**/*.test.ts"] },
});
