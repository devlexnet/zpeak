import { resolve } from "node:path";
import { defineConfig } from "vite";

// Tauri expects a fixed port and must see Rust compile errors in the terminal.
export default defineConfig({
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  build: {
    target: "safari16",
    outDir: "dist",
    rollupOptions: {
      input: {
        console: resolve(__dirname, "console.html"),
        indicator: resolve(__dirname, "indicator.html"),
        setup: resolve(__dirname, "setup.html"),
        result: resolve(__dirname, "result.html"),
      },
    },
  },
});
