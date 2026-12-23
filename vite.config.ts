import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import { viteSingleFile } from "vite-plugin-singlefile";
import pkg from "./package.json";

// 单 HTML 离线包：桌面端由 Tauri 自定义协议加载，浏览器里也能直接预览界面。
// 专属适配线（麒麟 V4 等 WebKitGTK 2.20 的老系统）：
// 1) target 降到 ES2015，去掉对象展开、可选链、async 等新语法；
// 2) 用 iife 经典脚本，避免依赖 <script type="module">（老引擎对模块支持不可靠）。
// 主线构建仍使用 es2019 + 默认模块输出。
const legacyBuild = Boolean(
  (globalThis as unknown as { process?: { env?: Record<string, string> } }).process?.env
    ?.VITE_LEGACY_TARGET,
);

export default defineConfig({
  // 界面显示的版本号只在 package.json 改一处，构建时统一注入
  define: {
    __APP_VERSION__: JSON.stringify(pkg.version),
  },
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
    target: legacyBuild ? "es2015" : "es2019",
    rollupOptions: legacyBuild
      ? { output: { format: "iife", inlineDynamicImports: true } }
      : {},
    assetsInlineLimit: 100000000,
    cssCodeSplit: false,
    reportCompressedSize: false,
    chunkSizeWarningLimit: 2000,
  },
});
