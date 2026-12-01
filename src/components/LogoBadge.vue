<script setup lang="ts">
withDefaults(defineProps<{ size?: number }>(), { size: 34 })
</script>

<template>
  <svg :width="size" :height="size" viewBox="0 0 48 48" fill="none">
    <circle cx="24" cy="24" r="17" stroke="#ffffff" stroke-width="2.4" />
    <circle
      cx="24"
      cy="24"
      r="10"
      stroke="rgba(255,255,255,0.55)"
      stroke-width="1.4"
    />
    <circle cx="24" cy="24" r="4" fill="#f5b942" />
    <path
      d="M24 7a17 17 0 0 1 13.3 6.4"
      stroke="#f5b942"
      stroke-width="3.4"
      stroke-linecap="round"
    />
    <path
      d="M40.8 26.5a17 17 0 0 1-9.8 11.9"
      stroke="rgba(245,185,66,0.55)"
      stroke-width="3.4"
      stroke-linecap="round"
    />
  </svg>
</template>
