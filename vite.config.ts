import path from "node:path";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { codeInspectorPlugin } from "code-inspector-plugin";

const isGouri = process.env.GOURI === "1";
const tauriCompatRoot = path.resolve(__dirname, ".gouri/tauri-compat");

const gouriAliases = isGouri
  ? [
      { find: "@tauri-apps/api/core", replacement: path.join(tauriCompatRoot, "core.js") },
      { find: "@tauri-apps/api/dpi", replacement: path.join(tauriCompatRoot, "dpi.js") },
      { find: "@tauri-apps/api/event", replacement: path.join(tauriCompatRoot, "event.js") },
      { find: "@tauri-apps/api/window", replacement: path.join(tauriCompatRoot, "window.js") },
      { find: "@tauri-apps/api/webviewWindow", replacement: path.join(tauriCompatRoot, "webviewWindow.js") },
      { find: "@tauri-apps/api/webview", replacement: path.join(tauriCompatRoot, "webview.js") },
      { find: "@tauri-apps/api/app", replacement: path.join(tauriCompatRoot, "app.js") },
      { find: "@tauri-apps/api/path", replacement: path.join(tauriCompatRoot, "path.js") },
      { find: "@tauri-apps/api/tray", replacement: path.join(tauriCompatRoot, "tray.js") },
      { find: "@tauri-apps/api/menu", replacement: path.join(tauriCompatRoot, "menu.js") },
      { find: "@tauri-apps/api", replacement: path.join(tauriCompatRoot, "index.js") },
      { find: "@tauri-apps/plugin-dialog", replacement: path.join(tauriCompatRoot, "plugin-dialog.js") },
      { find: "@tauri-apps/plugin-fs", replacement: path.join(tauriCompatRoot, "plugin-fs.js") },
      { find: "@tauri-apps/plugin-clipboard-manager", replacement: path.join(tauriCompatRoot, "plugin-clipboard.js") },
      { find: "@tauri-apps/plugin-clipboard", replacement: path.join(tauriCompatRoot, "plugin-clipboard.js") },
      { find: "@tauri-apps/plugin-shell", replacement: path.join(tauriCompatRoot, "plugin-shell.js") },
      { find: "@tauri-apps/plugin-opener", replacement: path.join(tauriCompatRoot, "plugin-opener.js") },
      { find: "@tauri-apps/plugin-process", replacement: path.join(tauriCompatRoot, "plugin-process.js") },
      { find: "@tauri-apps/plugin-updater", replacement: path.join(tauriCompatRoot, "plugin-updater.js") },
      { find: "@tauri-apps/plugin-notification", replacement: path.join(tauriCompatRoot, "plugin-notification.js") },
      { find: "@tauri-apps/plugin-os", replacement: path.join(tauriCompatRoot, "plugin-os.js") },
      { find: "@tauri-apps/plugin-global-shortcut", replacement: path.join(tauriCompatRoot, "plugin-global-shortcut.js") },
      { find: "@tauri-apps/plugin-autostart", replacement: path.join(tauriCompatRoot, "plugin-autostart.js") },
      { find: "@tauri-apps/plugin-window-state", replacement: path.join(tauriCompatRoot, "plugin-window-state.js") },
      { find: "@tauri-apps/plugin-deep-link", replacement: path.join(tauriCompatRoot, "plugin-deep-link.js") },
      { find: "@tauri-apps/plugin-sql", replacement: path.join(tauriCompatRoot, "plugin-sql.js") },
      { find: "@tauri-apps/plugin-log", replacement: path.join(tauriCompatRoot, "plugin-log.js") },
    ]
  : [];

export default defineConfig(({ command }) => ({
  root: "src",
  plugins: [
    command === "serve" &&
      codeInspectorPlugin({
        bundler: "vite",
      }),
    react(),
  ].filter(Boolean),
  base: "./",
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    rollupOptions: {
      // 托盘面板是单独的入口，不加载主界面
      input: {
        main: path.resolve(__dirname, "src/index.html"),
        "tray-panel": path.resolve(__dirname, "src/tray-panel.html"),
      },
    },
  },
  server: {
    port: 3000,
    strictPort: true,
  },
  resolve: {
    alias: [
      ...gouriAliases,
      { find: "@", replacement: path.resolve(__dirname, "./src") },
    ],
  },
  clearScreen: false,
  envPrefix: ["VITE_", "TAURI_"],
}));
