import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { readFileSync } from "node:fs";

const pkg = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf-8"));

export default defineConfig({
  plugins: [
    react(),
    // splash.html no pasa por el bundle de JS: se le pone la versión aquí.
    { name: "app-version-html", transformIndexHtml: (html) => html.replaceAll("__APP_VERSION__", pkg.version) },
  ],
  define: { __APP_VERSION__: JSON.stringify(pkg.version) },
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: {
    target: "esnext",
    rollupOptions: { input: { main: "index.html", splash: "splash.html" } },
  },
  optimizeDeps: { esbuildOptions: { target: "esnext" } },
});
