<script setup lang="ts">
import { computed } from 'vue'
import { formatBytes, stateText } from '../format'
import type { DeviceInfo, DiscInfo, PrivilegeInfo } from '../types'

const props = defineProps<{
  devices: DeviceInfo[]
  selectedId: string
  busy: boolean
  disc: DiscInfo | null
  discLoading: boolean
  privileges: PrivilegeInfo | null
  device: DeviceInfo | null
}>()

defineEmits<{
  (event: 'select', id: string): void
  (event: 'refresh'): void
  (event: 'grant'): void
  (event: 'eject'): void
}>()

const usedPercent = computed(() => {
  const disc = props.disc
  if (!disc || !disc.capacityBytes) return 0
  return Math.min(100, (disc.usedBytes / disc.capacityBytes) * 100)
})

const needGrant = computed(() => {
  return Boolean(
    props.privileges &&
      props.device &&
      !props.device.accessible &&
      !props.privileges.isAdmin &&
      props.privileges.platform !== 'windows'
  )
})
</script>

<template>
  <section class="panel">
    <div class="panel-head">
      <h2>刻录机</h2>
      <div class="head-actions">
        <button
          class="icon-btn"
          title="弹出光盘"
          aria-label="弹出光盘"
          :disabled="!disc?.present || busy || discLoading"
          @click="$emit('eject')"
        >
          <svg
            width="15"
            height="15"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <path d="m5 12 7-7 7 7" />
            <path d="M5 18h14" />
          </svg>
        </button>
        <button
          class="icon-btn"
          title="刷新"
          aria-label="刷新"
          :disabled="busy || discLoading"
          @click="$emit('refresh')"
        >
          <svg
            :class="{ spinning: busy || discLoading }"
            width="15"
            height="15"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <path d="M20 12a8 8 0 1 1-2.34-5.66" />
            <path d="M20 4v6h-6" />
          </svg>
        </button>
      </div>
    </div>

    <div class="drive-body">
      <div v-if="busy && !devices.length" class="empty slim busy-line">
        <span class="spinner" aria-hidden="true"></span>
        <span>扫描中</span>
      </div>
      <div v-else-if="!devices.length" class="empty slim">未发现刻录机</div>

      <div v-else class="device-chips vertical">
        <button
          v-for="device in devices"
          :key="device.id"
          class="chip"
          :class="{ active: device.id === selectedId }"
          @click="$emit('select', device.id)"
        >
          <span class="device-dot" :class="{ on: device.mediaPresent }"></span>
          <span class="chip-name">{{ device.name }}</span>
        </button>
      </div>

      <div v-if="device && discLoading" class="disc-block loading-line">
        <span class="spinner" aria-hidden="true"></span>
        <span>读取光盘中</span>
      </div>
      <template v-else-if="device && disc">
        <div class="disc-block">
          <div class="disc-top">
            <span class="state-badge" :class="disc.state">{{ stateText(disc.state) }}</span>
            <span v-if="disc.label" class="drive-label">{{ disc.label }}</span>
          </div>
          <div class="disc-media">
            {{ disc.mediaType }}
            <span class="info-wrap">
              <svg class="info-icon" width="14" height="14" viewBox="0 0 16 16" fill="none">
                <circle cx="8" cy="8" r="6.4" stroke="currentColor" stroke-width="1.3" />
                <path d="M8 4.7v3.7" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
                <circle cx="8" cy="11" r="0.9" fill="currentColor" />
              </svg>
              <span class="info-card">
                <b>光盘信息</b>
                <span v-if="disc.fs" class="row"><em>格式</em><b>{{ disc.fs }}</b></span>
                <span class="row"><em>状态</em><b>{{ stateText(disc.state) }}</b></span>
                <span class="row"><em>会话</em><b>{{ disc.sessions }}</b></span>
                <span class="row"><em>卷标</em><b>{{ disc.label || '—' }}</b></span>
                <span class="row"><em>容量</em><b>{{ formatBytes(disc.capacityBytes) }}</b></span>
                <span class="row"><em>已用</em><b>{{ formatBytes(disc.usedBytes) }}</b></span>
                <span class="row"><em>可擦写</em><b>{{ disc.rewritable ? '是' : '否' }}</b></span>
                <span class="row"><em>刻录机</em><b>{{ device?.name }}</b></span>
                <span class="row"><em>设备</em><b>{{ device?.path }}</b></span>
              </span>
            </span>
          </div>

          <div v-if="disc.capacityBytes" class="capacity">
            <div class="capacity-line">
              <span>{{ formatBytes(disc.usedBytes) }}</span>
              <span>{{ formatBytes(disc.capacityBytes) }}</span>
            </div>
            <div class="bar">
              <i :style="{ width: usedPercent + '%' }"></i>
            </div>
          </div>
        </div>
      </template>

      <div v-if="needGrant" class="notice warn grant">
        无设备权限<button v-if="privileges?.canElevate" class="link-btn" @click="$emit('grant')">授权</button>
      </div>
    </div>
  </section>
</template>

<style scoped>
.head-actions {
  display: flex;
  align-items: center;
  gap: 2px;
}

/* 刷新/弹出用中性悬停，不是删除操作 */
.head-actions .icon-btn:hover:not(:disabled) {
  background: var(--hairline-soft);
  color: var(--ink);
}

.spinning {
  animation: spin 0.75s linear infinite;
}
</style>
