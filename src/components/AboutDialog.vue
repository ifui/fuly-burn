<script setup lang="ts">
import LogoBadge from "./LogoBadge.vue";

defineProps<{ open: boolean }>();

const emit = defineEmits<{ close: [] }>();
const appVersion = __APP_VERSION__;
</script>

<template>
  <div v-if="open" class="modal-mask" @click.self="emit('close')">
    <div class="modal about-modal">
      <div class="logo-badge about-logo" aria-hidden="true">
        <LogoBadge :size="46" />
      </div>
      <h3>fuly刻录</h3>
      <p class="about-version">v{{ appVersion }} · CD / DVD / Blu-ray</p>
      <p class="about-text">
        为 Windows 与 Linux 打造的轻量光盘刻录工具，支持国产系统（X86、ARM64）。
        跨平台续刻、封盘、擦除，一步到位。
      </p>
      <p class="about-text" style="margin-top: 12px">
        联系我们： <a href="mailto:ifui@foxmail.com">ifui@foxmail.com</a>
      </p>
      <div class="modal-actions">
        <button class="btn-ghost" @click="emit('close')">关闭</button>
      </div>
    </div>
  </div>
</template>
