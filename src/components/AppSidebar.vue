<script setup lang="ts">
import DevicePanel from "./DevicePanel.vue";
import LogoBadge from "./LogoBadge.vue";
import type { DeviceInfo, DiscInfo, PrivilegeInfo } from "../types";

defineProps<{
  devices: DeviceInfo[];
  selectedId: string;
  busy: boolean;
  disc: DiscInfo | null;
  discLoading: boolean;
  privileges: PrivilegeInfo | null;
  device: DeviceInfo | null;
  desktop: boolean;
}>();

const emit = defineEmits<{
  select: [id: string];
  refresh: [];
  grant: [];
  eject: [];
  about: [];
}>();
</script>

<template>
  <aside class="side">
    <DevicePanel
      :devices="devices"
      :selected-id="selectedId"
      :busy="busy"
      :disc="disc"
      :disc-loading="discLoading"
      :privileges="privileges"
      :device="device"
      @select="emit('select', $event)"
      @refresh="emit('refresh')"
      @grant="emit('grant')"
      @eject="emit('eject')"
    />

    <div class="side-spacer"></div>

    <div class="side-foot">
      <div class="logo-badge" aria-hidden="true">
        <LogoBadge />
      </div>
      <p class="logo-name">fuly刻录</p>
      <p class="logo-meta">
        <div>v0.5.0 · CD / DVD</div>
        <button class="link-btn quiet" @click="emit('about')">关于</button>
      </p>
      <p v-if="!desktop" class="warn-text">预览模式 · 演示数据</p>
      <div class="side-foot-row"></div>
    </div>
  </aside>
</template>

<style scoped>
.logo-meta {
  display: flex;
  justify-content: space-between;
}
</style>
