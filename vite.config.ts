import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import { viteSingleFile } from "vite-plugin-singlefile";

// 单 HTML 离线包：桌面端由 Tauri 自定义协议加载，浏览器里也能直接预览界面。
// 专属适配线（麒麟 V4 等 WebKitGTK 2.20 的老系统）按 ES2016 目标编译：
// 对象展开（ES2018）、可选链/空值合并（ES2020）、async（ES2017）都会被降级，
// 避免新语法在目标机的 JS 引擎里解析失败导致白屏。主线构建仍使用 es2019。
const legacyBuild = Boolean(
  (globalThis as unknown as { process?: { env?: Record<string, string> } }).process?.env
    ?.VITE_LEGACY_TARGET,
);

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
    target: legacyBuild ? "es2016" : "es2019",
    assetsInlineLimit: 100000000,
    cssCodeSplit: false,
    reportCompressedSize: false,
    chunkSizeWarningLimit: 2000,
  },
});
