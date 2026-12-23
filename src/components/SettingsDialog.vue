<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  ARCHIVE_FORMAT_PRESETS,
  DEFAULT_ARCHIVE_SETTINGS,
  formatArchiveFolder,
  uniqueArchiveFolder,
  validateArchiveFormat,
  type ArchiveSettings,
} from "../archive";

const props = defineProps<{
  open: boolean;
  settings: ArchiveSettings;
  /** 续刻时盘上已有、且没被移除的顶层名字 */
  existing: string[];
  hidden: string[];
  now: Date;
}>();

const emit = defineEmits<{
  (event: "close"): void;
  (event: "save", settings: ArchiveSettings): void;
}>();

// 先在弹窗里编辑草稿，点“保存”才写回并持久化；非法输入不会影响本次刻录。
const enabled = ref(DEFAULT_ARCHIVE_SETTINGS.enabled);
const format = ref(DEFAULT_ARCHIVE_SETTINGS.format);

watch(
  () => props.open,
  (open) => {
    if (!open) return;
    enabled.value = props.settings.enabled;
    format.value = props.settings.format;
  },
  { immediate: true },
);

const error = computed(() =>
  enabled.value ? validateArchiveFormat(format.value) : "",
);
const base = computed(() =>
  enabled.value && !error.value
    ? formatArchiveFolder(format.value.trim(), props.now)
    : "",
);
const choice = computed(() =>
  base.value
    ? uniqueArchiveFolder(base.value, props.existing, props.hidden)
    : null,
);

function usePreset(preset: string): void {
  format.value = preset;
}

function resetDefaults(): void {
  enabled.value = DEFAULT_ARCHIVE_SETTINGS.enabled;
  format.value = DEFAULT_ARCHIVE_SETTINGS.format;
}

function close(): void {
  emit("close");
}

function save(): void {
  if (error.value) return;
  const cleaned = format.value.trim();
  emit("save", {
    enabled: enabled.value,
    // 关闭归档时也保留一个合法格式，免得下次打开才发现之前输入了无效字符
    format: validateArchiveFormat(cleaned)
      ? DEFAULT_ARCHIVE_SETTINGS.format
      : cleaned,
  });
  close();
}
</script>

<template>
  <div v-if="open" class="modal-mask" @click.self="close">
    <div
      class="modal settings-modal"
      role="dialog"
      aria-modal="true"
      aria-labelledby="settings-title"
    >
      <h3 id="settings-title">设置</h3>
      <p class="modal-sub">
        归档文件夹把每次刻录的内容按日期分组，光盘上再多文件也不容易乱。
      </p>

      <div class="opt-row archive-switch">
        <span class="opt-name">
          按日期自动建文件夹
          <small
            >每次刻录把全部内容放进一个日期文件夹；重名时依次追加
            -01、-02…</small
          >
        </span>
        <label class="check">
          <input v-model="enabled" type="checkbox" aria-label="按日期自动建文件夹" />
          <span class="box"></span>
        </label>
      </div>

      <template v-if="enabled">
        <div class="archive-field">
          <label class="field-label" for="archive-format">文件夹名格式</label>
          <input
            id="archive-format"
            v-model="format"
            class="input archive-input"
            :class="{ invalid: Boolean(error) }"
            maxlength="32"
            spellcheck="false"
            autocomplete="off"
            placeholder="MMDD"
          />
          <p class="field-hint">
            可用 <code>YYYY</code> 年、<code>YY</code> 两位年、<code>MM</code>
            月、<code>DD</code> 日，其他文字原样保留。
          </p>
          <div class="preset-row" aria-label="常用格式">
            <button
              v-for="preset in ARCHIVE_FORMAT_PRESETS"
              :key="preset"
              type="button"
              class="preset-chip"
              :class="{ active: format.trim() === preset }"
              @click="usePreset(preset)"
            >
              {{ preset }}
            </button>
          </div>
          <p v-if="error" class="field-error" role="alert">{{ error }}</p>
        </div>

        <div v-if="choice" class="archive-preview">
          <span class="preview-tag">今天生成</span>
          <span class="preview-folder">
            <svg
              width="15"
              height="15"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="1.8"
              aria-hidden="true"
            >
              <path
                d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z"
                stroke-linejoin="round"
              />
            </svg>
            {{ choice.name }}/
          </span>
          <span v-if="choice.renamed" class="preview-note"
            >光盘已有 {{ base }}/，自动顺延</span
          >
          <span v-else class="preview-note"
            >若光盘已有同名，会自动顺延为 {{ base }}-01</span
          >
        </div>
      </template>
      <p v-else class="archive-off-note">
        关闭后，内容仍像现在一样直接放在光盘根目录。
      </p>

      <div class="modal-actions settings-actions">
        <button class="link-btn reset-btn" type="button" @click="resetDefaults">
          恢复默认
        </button>
        <span class="action-spacer"></span>
        <button class="btn-ghost" type="button" @click="close">取消</button>
        <button
          class="primary-btn"
          type="button"
          :disabled="Boolean(error)"
          @click="save"
        >
          保存
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.modal-sub {
  margin: 6px 0 20px;
}

.archive-switch {
  padding-top: 4px;
  border-top: 0;
  align-items: flex-start;
}

.archive-switch .opt-name {
  max-width: 360px;
}

.archive-switch .opt-name small {
  line-height: 1.6;
}

.archive-field {
  margin-top: 4px;
  padding-top: 16px;
  border-top: 1px solid var(--parchment);
}

.field-label {
  display: block;
  margin-bottom: 8px;
  font-size: 12px;
  color: var(--ink-48);
  letter-spacing: -0.12px;
}

.archive-input {
  width: 220px;
  max-width: 100%;
  font-family: var(--font-mono);
  font-size: 12.5px;
}

.archive-input.invalid {
  border-color: var(--danger);
}

.field-hint {
  margin: 8px 0 0;
  font-size: 11.5px;
  line-height: 1.7;
  color: var(--ink-48);
  letter-spacing: -0.12px;
}

.field-hint code {
  padding: 1px 5px;
  border-radius: 4px;
  background: var(--parchment);
  font-family: var(--font-mono);
  font-size: 11px;
  color: var(--ink-80);
}

.preset-row {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 12px;
}

.preset-chip {
  height: 28px;
  padding: 0 12px;
  border: 1px solid var(--hairline);
  border-radius: var(--radius-pill);
  background: var(--canvas);
  color: var(--ink-80);
  font-family: var(--font-mono);
  font-size: 11.5px;
  letter-spacing: -0.12px;
  transition:
    border-color var(--motion),
    color var(--motion),
    background var(--motion);
}

.preset-chip:hover {
  border-color: var(--blue-focus);
  color: var(--blue);
}

.preset-chip.active {
  border-color: var(--blue);
  background: var(--blue);
  color: #ffffff;
}

.field-error {
  margin: 8px 0 0;
  font-size: 12px;
  color: var(--danger);
  letter-spacing: -0.12px;
}

.archive-preview {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px 8px;
  margin-top: 16px;
  padding: 10px 12px;
  border-radius: var(--radius-md);
  background: var(--parchment);
  font-size: 12px;
  line-height: 1.6;
  letter-spacing: -0.12px;
}

.preview-tag {
  color: var(--ink-48);
}

.preview-folder {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-weight: 600;
  color: var(--ink);
  word-break: break-all;
}

.preview-folder svg {
  flex: none;
  color: var(--warning);
}

.preview-note {
  color: var(--ink-48);
}

.archive-off-note {
  margin: 12px 0 0;
  padding: 10px 12px;
  border-radius: var(--radius-md);
  background: var(--parchment);
  font-size: 12px;
  color: var(--ink-48);
  letter-spacing: -0.12px;
}

.settings-actions {
  align-items: center;
}

.action-spacer {
  flex: 1;
}

.reset-btn {
  font-size: 12px;
  color: var(--ink-48);
}

.reset-btn:hover:not(:disabled) {
  color: var(--blue);
}
</style>
