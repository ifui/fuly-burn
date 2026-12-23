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
  settings: [];
  about: [];
}>();

const appVersion = __APP_VERSION__;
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
      <div class="logo-meta">
        <div>v{{ appVersion }} · CD / DVD</div>
        <span class="meta-links">
          <button class="link-btn quiet" type="button" @click="emit('settings')">
            设置
          </button>
          <button class="link-btn quiet" type="button" @click="emit('about')">
            关于
          </button>
        </span>
      </div>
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

.meta-links {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  white-space: nowrap;
}
</style>
