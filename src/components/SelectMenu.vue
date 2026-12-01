<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'

export interface SelectOption {
  value: number
  label: string
}

const props = defineProps<{
  modelValue: number
  options: SelectOption[]
  disabled?: boolean
}>()

const emit = defineEmits<{
  (event: 'update:modelValue', value: number): void
}>()

const open = ref(false)
const dropUp = ref(false)
const root = ref<HTMLElement | null>(null)

const current = computed(
  () => props.options.find((option) => option.value === props.modelValue) ?? props.options[0]
)

function toggle(): void {
  if (props.disabled) return
  open.value = !open.value
  if (open.value && root.value) {
    // 被弹窗等滚动容器挡住时向上展开；按最近的裁剪容器算可用空间，而不是视口
    const rect = root.value.getBoundingClientRect()
    const clip = clipParent(root.value)
    const limitBottom = clip ? Math.min(window.innerHeight, clip.bottom) : window.innerHeight
    const limitTop = clip ? Math.max(0, clip.top) : 0
    dropUp.value = limitBottom - rect.bottom < 240 && rect.top - limitTop > 240
  }
}

function clipParent(el: HTMLElement): DOMRect | null {
  let node: HTMLElement | null = el.parentElement
  while (node) {
    const overflow = getComputedStyle(node).overflowY
    if (overflow === 'auto' || overflow === 'scroll' || overflow === 'hidden' || overflow === 'clip') {
      return node.getBoundingClientRect()
    }
    node = node.parentElement
  }
  return null
}

function choose(value: number): void {
  emit('update:modelValue', value)
  open.value = false
}

function onDocClick(event: MouseEvent): void {
  if (root.value && !root.value.contains(event.target as Node)) open.value = false
}

function onKey(event: KeyboardEvent): void {
  if (event.key === 'Escape') open.value = false
}

onMounted(() => {
  document.addEventListener('mousedown', onDocClick)
  document.addEventListener('keydown', onKey)
})

onUnmounted(() => {
  document.removeEventListener('mousedown', onDocClick)
  document.removeEventListener('keydown', onKey)
})
</script>

<template>
  <div ref="root" class="select">
    <button
      type="button"
      class="select-trigger"
      :class="{ open, up: dropUp }"
      :disabled="disabled"
      @click="toggle"
    >
      <span>{{ current?.label }}</span>
      <svg class="chev" width="10" height="10" viewBox="0 0 12 12" fill="none">
        <path d="M2.5 4.5 6 8l3.5-3.5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
    </button>

    <Transition name="menu">
      <div v-if="open" class="select-menu" :class="{ up: dropUp }" role="listbox">
        <button
          v-for="option in options"
          :key="option.value"
          type="button"
          class="select-item"
          :class="{ active: option.value === modelValue }"
          role="option"
          :aria-selected="option.value === modelValue"
          @click="choose(option.value)"
        >
          <span>{{ option.label }}</span>
          <svg v-if="option.value === modelValue" width="12" height="12" viewBox="0 0 12 12" fill="none">
            <path d="M2 6.2 4.8 9 10 3.4" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
        </button>
      </div>
    </Transition>
  </div>
</template>
