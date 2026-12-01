import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import { viteSingleFile } from "vite-plugin-singlefile";

// 单 HTML 离线包：桌面端由 Tauri 自定义协议加载，浏览器里也能直接预览界面。
export default defineConfig({
  base: "./",
  clearScreen: false,
  plugins: [vue(), viteSingleFile()],
  server: {
    port: 4400,
    strictPort: true,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
  build: {
    target: "es2019",
    assetsInlineLimit: 100000000,
    cssCodeSplit: false,
    reportCompressedSize: false,
    chunkSizeWarningLimit: 2000,
  },
});
