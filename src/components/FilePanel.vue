<script setup lang="ts">
import { computed, ref } from "vue";
import { formatBytes } from "../format";
import type { PathInfo } from "../types";

const props = defineProps<{
  files: PathInfo[];
  totalBytes: number;
  burning: boolean;
  discFiles: string[];
  hidden: string[];
  /** 光盘原有内容是否已全部标为隐藏 */
  allHidden: boolean;
  /** 解析后的归档文件夹名；关闭归档或没有文件时为空 */
  archiveFolder: string;
  /** 日期格式直接生成的基础名，用于说明编号因何顺延 */
  archiveBase: string;
  archiveRenamed: boolean;
}>();

defineEmits<{
  (event: "remove", index: number): void;
  (event: "clear"): void;
  (event: "toggle-hide", name: string): void;
  (event: "toggle-hide-all", hide: boolean): void;
  (event: "settings"): void;
}>();

const over = ref(false);

function onDragOver(event: DragEvent): void {
  event.preventDefault();
  over.value = true;
}

function onDragLeave(): void {
  over.value = false;
}

function onDrop(event: DragEvent): void {
  event.preventDefault();
  over.value = false;
}

function isHidden(name: string): boolean {
  return props.hidden.includes(name);
}

// 本次添加的顶层文件与盘上原有同名（ISO9660 不区分大小写），刻录后会替换原文件
const conflicts = computed(() => {
  // 开启日期归档后顶层只有一个全新的日期文件夹，不会覆盖原有同名文件
  if (props.archiveFolder) return [];
  if (!props.discFiles.length) return [];
  const existing = new Set(
    props.discFiles.map((name) => name.replace(/\/+$/, "").toLowerCase()),
  );
  return props.files
    .map((file) => file.name)
    .filter((name) => existing.has(name.toLowerCase()));
});
</script>

<template>
  <section class="panel grow">
    <div class="panel-head">
      <h2>刻录内容</h2>
      <span class="hint" v-if="files.length"
        >{{ files.length }} 项 · {{ formatBytes(totalBytes) }}</span
      >
    </div>

    <div
      class="file-wrap"
      @dragover="onDragOver"
      @dragleave="onDragLeave"
      @drop="onDrop"
    >
      <div class="file-toolbar">
        <span class="drop-hint" :class="{ over }">{{
          over ? "松手添加" : ""
        }}</span>
        <div v-if="files.length" class="toolbar-actions">
          <button
            class="pill-ghost"
            :disabled="burning"
            @click="$emit('clear')"
          >
            清空
          </button>
        </div>
      </div>

      <div v-if="!files.length" class="drop-empty">
        <svg
          width="28"
          height="28"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.6"
        >
          <path
            d="M12 16V4m0 0 4 4m-4-4L8 8"
            stroke-linecap="round"
            stroke-linejoin="round"
          />
          <path
            d="M4 15v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3"
            stroke-linecap="round"
          />
        </svg>
        <p>拖入文件或文件夹</p>
      </div>

      <template v-else>
        <div v-if="archiveFolder" class="archive-folder">
          <span class="archive-folder-icon" aria-hidden="true">
            <svg
              width="17"
              height="17"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.8"
            >
              <path
                d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z"
                stroke-linejoin="round"
              />
            </svg>
          </span>
          <span class="archive-folder-name" :title="archiveFolder + '/'">{{
            archiveFolder
          }}/</span>
          <span class="archive-badge">日期归档</span>
          <span v-if="archiveRenamed" class="archive-note"
            >{{ archiveBase }}01 等编号已被占用，已顺延</span
          >
          <button
            class="link-btn archive-settings-link"
            type="button"
            :disabled="burning"
            @click="$emit('settings')"
          >
            更改设置
          </button>
        </div>

        <ul class="file-list" :class="{ nested: Boolean(archiveFolder) }">
          <li v-for="(file, index) in files" :key="file.path" class="file-item">
            <span class="file-icon" :class="{ dir: file.isDir }">
              <svg
                v-if="file.isDir"
                width="17"
                height="17"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="1.8"
              >
                <path
                  d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z"
                  stroke-linejoin="round"
                />
              </svg>
              <svg
                v-else
                width="16"
                height="16"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="1.8"
              >
                <path
                  d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8l-5-5Z"
                  stroke-linejoin="round"
                />
                <path d="M14 3v5h5" stroke-linejoin="round" />
              </svg>
            </span>
            <span class="file-meta">
              <span class="file-name">{{ file.name }}</span>
              <span class="file-path">{{ file.path }}</span>
            </span>
            <span class="file-size">{{
              file.isDir ? "文件夹" : formatBytes(file.size)
            }}</span>
            <button
              class="icon-btn"
              title="移除"
              :disabled="burning"
              @click="$emit('remove', index)"
            >
              <svg
                width="15"
                height="15"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
              >
                <path d="M6 6l12 12M18 6 6 18" stroke-linecap="round" />
              </svg>
            </button>
          </li>
        </ul>
      </template>

      <template v-if="discFiles.length">
        <div class="exist-head">
          <span>光盘原有</span>
          <span class="exist-head-actions">
            <span v-if="hidden.length" class="exist-count"
              >删 {{ hidden.length }}</span
            >
            <button
              class="link-btn quiet"
              type="button"
              :disabled="burning"
              @click="$emit('toggle-hide-all', !allHidden)"
            >
              {{ allHidden ? "全部恢复" : "全部隐藏" }}
            </button>
          </span>
        </div>
        <div v-if="conflicts.length" class="exist-warn">
          {{ conflicts.length }} 项同名，刻录后替换原有
        </div>
        <ul class="file-list exist-list">
          <li
            v-for="name in discFiles"
            :key="name"
            class="file-item exist"
            :class="{ marked: isHidden(name) }"
          >
            <span class="file-icon" :class="{ dir: name.endsWith('/') }">
              <svg
                v-if="name.endsWith('/')"
                width="17"
                height="17"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="1.8"
              >
                <path
                  d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z"
                  stroke-linejoin="round"
                />
              </svg>
              <svg
                v-else
                width="16"
                height="16"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="1.8"
              >
                <path
                  d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8l-5-5Z"
                  stroke-linejoin="round"
                />
                <path d="M14 3v5h5" stroke-linejoin="round" />
              </svg>
            </span>
            <span class="file-meta">
              <span class="file-name">{{ name.replace(/\/$/, "") }}</span>
            </span>
            <button
              class="icon-btn"
              :title="isHidden(name) ? '恢复' : '删除'"
              :disabled="burning"
              @click="$emit('toggle-hide', name)"
            >
              <svg
                v-if="!isHidden(name)"
                width="15"
                height="15"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
              >
                <path d="M6 6l12 12M18 6 6 18" stroke-linecap="round" />
              </svg>
              <svg
                v-else
                width="15"
                height="15"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
              >
                <path d="M3 12a9 9 0 1 0 3-6.7L3 8" stroke-linecap="round" />
                <path
                  d="M3 3v5h5"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                />
              </svg>
            </button>
          </li>
        </ul>
      </template>
    </div>
  </section>
</template>

<style scoped>
.toolbar-actions {
  align-items: center;
}

.archive-folder {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 4px 8px;
  margin-bottom: 6px;
  padding: 9px 10px;
  border: 1px solid var(--hairline-soft);
  border-radius: var(--radius-md);
  background: var(--parchment);
}

.archive-folder-icon {
  display: grid;
  place-items: center;
  flex: none;
  width: 24px;
  height: 24px;
  border-radius: var(--radius-sm);
  background: var(--canvas);
  color: var(--warning);
}

.archive-folder-name {
  min-width: 0;
  font-size: 13px;
  font-weight: 600;
  letter-spacing: -0.224px;
  color: var(--ink);
  word-break: break-all;
}

.archive-badge {
  padding: 2px 7px;
  border-radius: var(--radius-pill);
  background: var(--canvas);
  border: 1px solid var(--hairline);
  color: var(--ink-48);
  font-size: 10.5px;
  line-height: 1.5;
  letter-spacing: -0.08px;
  white-space: nowrap;
}

.archive-note {
  font-size: 11.5px;
  color: var(--ink-48);
  letter-spacing: -0.12px;
}

.archive-settings-link {
  margin-left: auto;
  flex: none;
  font-size: 12px;
  padding: 2px 6px;
}

.file-list.nested {
  /* 给归档文件夹标题留出高度，整块不显得比原来更挤 */
  max-height: 410px;
}
</style>
