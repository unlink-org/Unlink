import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, host: "127.0.0.1" },
  build: {
    sourcemap: false,
    // Keep fonts and images as files: the CSP does not need to allow inline data.
    assetsInlineLimit: 0,
  },
});
