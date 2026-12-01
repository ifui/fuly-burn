<script setup lang="ts">
import { nextTick, ref, watch } from 'vue'

interface LogLine {
  text: string
  level: string
}

const props = defineProps<{
  open: boolean
  title: string
  subtitle: string
  percent: number | null
  phase: string
  burning: boolean
  phaseText: string
  logs: LogLine[]
}>()

const emit = defineEmits<{ cancel: []; close: [] }>()

const logBox = ref<HTMLElement | null>(null)

// 日志增长时自动滚到底部
watch(
  () => props.logs.length,
  () => {
    void nextTick(() => {
      if (logBox.value) logBox.value.scrollTop = logBox.value.scrollHeight
    })
  },
)
</script>

<template>
  <div v-if="open" class="modal-mask">
    <div class="modal progress-modal">
      <h3>{{ title }}</h3>
      <p v-if="!burning && subtitle" class="modal-sub">{{ subtitle }}</p>
      <div class="progress-top">
        <span class="progress-num">{{
          percent !== null ? Math.round(percent) + "%" : "—"
        }}</span>
        <span class="hint">{{ phaseText }}</span>
      </div>
      <div class="progress-track">
        <div
          class="progress-fill"
          :class="{
            busy: burning && phase === 'writing' && percent !== null,
            indeterminate: burning && percent === null,
            done: phase === 'done',
            error: phase === 'error',
          }"
          :style="{ width: (percent ?? 0) + '%' }"
        ></div>
      </div>
      <div ref="logBox" class="log-box">
        <div v-if="!logs.length" class="log-line">…</div>
        <div
          v-for="(line, index) in logs"
          :key="index"
          class="log-line"
          :class="line.level"
        >
          {{ line.text }}
        </div>
      </div>
      <div class="modal-actions">
        <button v-if="burning" class="danger-btn" @click="emit('cancel')">
          取消
        </button>
        <button v-else class="btn-ghost" @click="emit('close')">关闭</button>
      </div>
    </div>
  </div>
</template>
