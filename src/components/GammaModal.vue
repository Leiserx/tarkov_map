<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import { CopyDocument, Plus, RefreshLeft } from '@element-plus/icons-vue';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { ElMessage, ElMessageBox } from 'element-plus';

interface GammaProfile {
  id: string;
  name: string;
  monitorId: string;
  gamma: number;
  brightness: number;
  contrast: number;
  shortcut: string;
}

interface GammaStatus {
  profiles: GammaProfile[];
  displays: { id: string; label: string; primary: boolean }[];
  activeProfiles: Record<string, string>;
  warning: string | null;
}

type GammaAction =
  | { type: 'status' | 'reset' }
  | { type: 'save'; profiles: GammaProfile[] }
  | { type: 'apply'; id: string };

const visible = defineModel<boolean>('visible', { required: true });
const status = ref<GammaStatus>({ profiles: [], displays: [], activeProfiles: {}, warning: null });
const draft = ref<GammaProfile | null>(null);
const baseline = ref<GammaProfile | null>(null);
const busy = ref(false);
const error = ref('');
const shortcutHint = ref('');
const DEFAULT_PROFILE_IDS = new Set(['default-neutral', 'default-night']);

const editingSaved = computed(() =>
  status.value.profiles.some((profile) => profile.id === draft.value?.id)
);
const isDefaultProfile = computed(() =>
  Boolean(draft.value && DEFAULT_PROFILE_IDS.has(draft.value.id))
);
const isSingleKeyShortcut = computed(
  () => Boolean(draft.value?.shortcut) && !draft.value!.shortcut.includes('+')
);
const isActiveDraft = computed(() =>
  Boolean(draft.value && status.value.activeProfiles[draft.value.monitorId] === draft.value.id)
);

const isDirty = computed(() => {
  if (!draft.value || isDefaultProfile.value) return false;
  if (!editingSaved.value) return true;
  if (!baseline.value) return false;
  const a = draft.value;
  const b = baseline.value;
  return (
    a.name !== b.name ||
    a.monitorId !== b.monitorId ||
    a.gamma !== b.gamma ||
    a.brightness !== b.brightness ||
    a.contrast !== b.contrast ||
    a.shortcut !== b.shortcut
  );
});

const canSave = computed(() =>
  Boolean(
    draft.value &&
      !busy.value &&
      !isDefaultProfile.value &&
      draft.value.name.trim() &&
      draft.value.monitorId
  )
);

const previewStyle = computed(() => {
  if (!draft.value) return {};
  const bright = Math.max(0.4, draft.value.gamma + draft.value.brightness * 1.4);
  const contrast = Math.max(0.5, draft.value.contrast);
  return { filter: `brightness(${bright.toFixed(2)}) contrast(${contrast.toFixed(2)})` };
});

const SHORTCUT_KEY_MAP: Record<string, string> = {
  NumpadMultiply: 'NumpadMultiply',
  NumpadAdd: 'NumpadAdd',
  NumpadSubtract: 'NumpadSubtract',
  NumpadDecimal: 'NumpadDecimal',
  NumpadDivide: 'NumpadDivide',
  NumpadEnter: 'Enter',
  Insert: 'Insert',
  Delete: 'Delete',
  Home: 'Home',
  End: 'End',
  PageUp: 'PageUp',
  PageDown: 'PageDown',
  ArrowUp: 'Up',
  ArrowDown: 'Down',
  ArrowLeft: 'Left',
  ArrowRight: 'Right',
  Space: 'Space',
  Enter: 'Enter',
  Backspace: 'Backspace',
  Escape: 'Escape',
  Pause: 'Pause',
  ScrollLock: 'ScrollLock',
  CapsLock: 'CapsLock',
  PrintScreen: 'PrintScreen',
  Backquote: 'Backquote',
  Minus: 'Minus',
  Equal: 'Equal',
  BracketLeft: 'BracketLeft',
  BracketRight: 'BracketRight',
  Backslash: 'Backslash',
  Semicolon: 'Semicolon',
  Quote: 'Quote',
  Comma: 'Comma',
  Period: 'Period',
  Slash: 'Slash',
};

function mapShortcutKey(code: string): string {
  if (/^(Key[A-Z]|Digit[0-9])$/.test(code)) return code.slice(-1);
  if (/^Numpad[0-9]$/.test(code)) return `Num${code.slice(-1)}`;
  if (/^F([1-9]|1[0-2])$/.test(code)) return code;
  return SHORTCUT_KEY_MAP[code] ?? '';
}

async function request(action: GammaAction): Promise<boolean> {
  if (busy.value) return false;
  busy.value = true;
  error.value = '';
  try {
    status.value = await invoke<GammaStatus>('gamma_tool', { action });
    return true;
  } catch (reason) {
    error.value = String(reason);
    return false;
  } finally {
    busy.value = false;
  }
}

watch(visible, async (open) => {
  if (open && (await request({ type: 'status' }))) {
    edit(status.value.profiles[0]);
  }
});

function edit(profile?: GammaProfile) {
  shortcutHint.value = '';
  const next: GammaProfile = profile
    ? { ...profile }
    : {
        id: crypto.randomUUID(),
        name: '',
        monitorId: status.value.displays[0]?.id ?? '',
        gamma: 1,
        brightness: 0,
        contrast: 1,
        shortcut: '',
      };
  draft.value = next;
  baseline.value = profile ? { ...profile } : null;
}

function discardDraft() {
  shortcutHint.value = '';
  if (baseline.value) {
    draft.value = { ...baseline.value };
  } else {
    edit(status.value.profiles[0]);
  }
}

function duplicateDraft() {
  if (!draft.value) return;
  const baseName = draft.value.name.trim() || 'Gamma 配置';
  const nextName = `${baseName} 副本`.slice(0, 40);
  shortcutHint.value = '';
  draft.value = {
    ...draft.value,
    id: crypto.randomUUID(),
    name: nextName,
    // 清空快捷键避免与原配置冲突
    shortcut: '',
  };
  baseline.value = null;
}

function resetNeutral() {
  if (!draft.value || isDefaultProfile.value) return;
  draft.value.gamma = 1;
  draft.value.brightness = 0;
  draft.value.contrast = 1;
}

function recordShortcut(event: KeyboardEvent) {
  if (event.key === 'Tab') return;
  event.preventDefault();
  event.stopPropagation();
  if (!draft.value || isDefaultProfile.value || ['Control', 'Alt', 'Shift', 'Meta'].includes(event.key)) return;
  const modifiers = [
    event.ctrlKey && 'Ctrl',
    event.altKey && 'Alt',
    event.shiftKey && 'Shift',
    event.metaKey && 'Win',
  ].filter(Boolean);
  const key = mapShortcutKey(event.code);
  if (!key) {
    shortcutHint.value = '暂不支持该按键，请换用字母、数字、小键盘、F1–F12、方向键或常用符号键';
    return;
  }
  shortcutHint.value = '';
  draft.value.shortcut = [...modifiers, key].join('+');
}

async function save() {
  if (!draft.value || !canSave.value || isDefaultProfile.value) return;
  const profile = { ...draft.value, name: draft.value.name.trim() };
  const profiles = editingSaved.value
    ? status.value.profiles.map((item) => (item.id === profile.id ? profile : item))
    : [...status.value.profiles, profile];
  if (await request({ type: 'save', profiles })) {
    edit(profile);
    ElMessage.success('Gamma 配置已保存');
  }
}

async function remove() {
  const profile = draft.value;
  if (!profile || DEFAULT_PROFILE_IDS.has(profile.id)) return;
  try {
    await ElMessageBox.confirm(`删除「${profile.name}」及其快捷键？`, '删除 Gamma 配置', {
      confirmButtonText: '删除',
      cancelButtonText: '取消',
      type: 'warning',
    });
  } catch {
    return;
  }
  const profiles = status.value.profiles.filter((item) => item.id !== profile.id);
  if (await request({ type: 'save', profiles })) {
    edit(status.value.profiles[0]);
    ElMessage.success('配置已删除');
  }
}

let unlisten: (() => void) | undefined;
let unmounted = false;
onMounted(async () => {
  try {
    const dispose = await listen<{
      name: string;
      error: string | null;
      activeProfiles: Record<string, string>;
    }>('gamma-hotkey-result', ({ payload }) => {
      status.value.activeProfiles = payload.activeProfiles;
      if (payload.error) ElMessage.error(payload.error);
      else ElMessage.success(`Gamma 已切换到「${payload.name}」`);
    });
    if (unmounted) dispose();
    else unlisten = dispose;
  } catch (reason) {
    error.value = String(reason);
  }
});
onUnmounted(() => {
  unmounted = true;
  unlisten?.();
});
</script>

<template>
  <el-dialog v-model="visible" width="min(720px, 94vw)" class="gamma-dialog" :show-close="true">
    <template #header>
      <div class="gamma-header">
        <span class="header-accent" aria-hidden="true" />
        <span class="header-title">小蝴蝶 · 显示器调节</span>
        <span v-if="isDirty" class="header-dirty-pill">
          <i class="dirty-dot" />{{ editingSaved ? '有未保存修改' : '新建未保存' }}
        </span>
      </div>
    </template>

    <div class="gamma-layout" v-loading="busy">
      <!-- 左侧配置列表 -->
      <aside class="profiles-pane" aria-label="已保存的配置">
        <button type="button" class="new-profile-btn" @click="edit()">
          <el-icon :size="13"><Plus /></el-icon>
          <span>新建配置</span>
        </button>

        <div class="profiles-list">
          <button
            v-for="profile in status.profiles"
            :key="profile.id"
            type="button"
            class="profile-card"
            :class="{ 'is-selected': draft?.id === profile.id }"
            :aria-pressed="draft?.id === profile.id"
            @click="edit(profile)"
          >
            <div class="profile-top">
              <strong class="profile-name">{{ profile.name }}</strong>
              <span
                v-if="status.activeProfiles[profile.monitorId] === profile.id"
                class="profile-active-tag"
              >
                当前
              </span>
              <span
                v-else-if="DEFAULT_PROFILE_IDS.has(profile.id)"
                class="profile-preset-tag"
              >
                预设
              </span>
            </div>
            <div class="profile-metrics mono-text">
              G {{ profile.gamma.toFixed(2) }} · B {{ Math.round(profile.brightness * 100) }}% · C {{ profile.contrast.toFixed(2) }}
            </div>
            <div v-if="profile.shortcut" class="profile-shortcut-row">
              <kbd class="keycap mono-text">{{ profile.shortcut }}</kbd>
            </div>
          </button>
        </div>

        <button
          type="button"
          class="reset-gamma-btn"
          :disabled="busy"
          @click="request({ type: 'reset' })"
        >
          <el-icon :size="13"><RefreshLeft /></el-icon>
          <span>恢复原始 Gamma</span>
        </button>
      </aside>

      <!-- 右侧参数编辑区 -->
      <div class="gamma-right">
        <div class="gamma-editor" :class="{ 'has-savebar': isDirty }">
          <el-alert
            v-if="status.warning"
            :title="status.warning"
            type="warning"
            :closable="false"
            show-icon
            class="gamma-alert"
          />
          <el-alert
            v-if="error"
            :title="error"
            type="error"
            :closable="false"
            show-icon
            class="gamma-alert"
          />

          <template v-if="draft">
            <div class="editor-head">
              <div>
                <div class="editor-title-row">
                  <h3 class="editor-title">{{ editingSaved ? draft.name || '未命名配置' : '新建 Gamma 配置' }}</h3>
                  <span v-if="isDefaultProfile" class="readonly-pill">预设只读</span>
                </div>
                <p class="editor-subtitle">
                  {{
                    isDefaultProfile
                      ? '默认预设不允许修改或删除，可复制出一份自定义配置进行调整。'
                      : '仅适用于支持色彩调节的 Windows SDR 显示器，建议以管理员身份运行。'
                  }}
                </p>
              </div>
              <div class="editor-head-actions">
                <el-button
                  v-if="editingSaved"
                  size="small"
                  :disabled="busy"
                  @click="duplicateDraft"
                >
                  <el-icon class="btn-icon"><CopyDocument /></el-icon>
                  复制一份
                </el-button>
                <el-button
                  v-if="editingSaved"
                  size="small"
                  :type="isActiveDraft ? 'success' : 'primary'"
                  plain
                  :disabled="busy"
                  @click="request({ type: 'apply', id: draft.id })"
                >
                  {{ isActiveDraft ? '重新应用' : '应用配置' }}
                </el-button>
                <el-button
                  v-if="editingSaved && !isDefaultProfile"
                  size="small"
                  type="danger"
                  plain
                  :disabled="busy"
                  @click="remove"
                >
                  删除
                </el-button>
              </div>
            </div>

            <div class="meta-grid">
              <div class="field-block">
                <label class="field-label">配置名称</label>
                <el-input
                  v-model="draft.name"
                  maxlength="40"
                  placeholder="例如 夜间夜视"
                  :disabled="isDefaultProfile"
                />
              </div>
              <div class="field-block">
                <label class="field-label">目标显示器</label>
                <el-select
                  v-model="draft.monitorId"
                  placeholder="选择显示器"
                  :disabled="isDefaultProfile"
                >
                  <el-option
                    v-for="display in status.displays"
                    :key="display.id"
                    :label="display.label"
                    :value="display.id"
                  />
                </el-select>
              </div>
            </div>

            <!-- 亮度阶梯参考条 -->
            <div class="preview-card">
              <div class="preview-head">
                <span class="field-label">明暗阶梯参考</span>
                <button
                  v-if="!isDefaultProfile"
                  type="button"
                  class="reset-inline-btn"
                  @click="resetNeutral"
                >
                  重置为默认参数
                </button>
              </div>
              <div class="preview-ramp" :style="previewStyle" aria-hidden="true">
                <span v-for="i in 8" :key="i" class="ramp-step" />
              </div>
            </div>

            <!-- 三项滑块卡片 -->
            <div class="slider-card" :class="{ 'is-readonly': isDefaultProfile }">
              <div class="slider-row">
                <div class="slider-head">
                  <span class="slider-name">Gamma</span>
                  <span class="slider-val mono-text">{{ draft.gamma.toFixed(2) }}</span>
                </div>
                <el-slider
                  v-model="draft.gamma"
                  :min="0.7"
                  :max="1.5"
                  :step="0.01"
                  :disabled="isDefaultProfile"
                  aria-label="Gamma"
                />
              </div>

              <div class="slider-row">
                <div class="slider-head">
                  <span class="slider-name">亮度 Brightness</span>
                  <span class="slider-val mono-text">{{ draft.brightness >= 0 ? '+' : '' }}{{ Math.round(draft.brightness * 100) }}%</span>
                </div>
                <el-slider
                  v-model="draft.brightness"
                  :min="-0.15"
                  :max="0.15"
                  :step="0.01"
                  :disabled="isDefaultProfile"
                  aria-label="亮度 Brightness"
                />
              </div>

              <div class="slider-row">
                <div class="slider-head">
                  <span class="slider-name">对比度 Contrast</span>
                  <span class="slider-val mono-text">{{ draft.contrast.toFixed(2) }}</span>
                </div>
                <el-slider
                  v-model="draft.contrast"
                  :min="0.75"
                  :max="1.25"
                  :step="0.01"
                  :disabled="isDefaultProfile"
                  aria-label="对比度 Contrast"
                />
              </div>
            </div>

            <!-- 快捷键卡片 -->
            <div class="shortcut-card">
              <div class="field-label">全局快捷键</div>
              <div class="shortcut-row">
                <input
                  class="shortcut-input mono-text"
                  :value="draft.shortcut"
                  :placeholder="isDefaultProfile ? '预设配置不可修改快捷键' : '点击此处，然后按下任意按键或组合键'"
                  :disabled="isDefaultProfile"
                  readonly
                  aria-label="录入全局快捷键"
                  @keydown="recordShortcut"
                />
                <el-button
                  size="small"
                  :disabled="isDefaultProfile || !draft.shortcut"
                  @click="draft.shortcut = ''; shortcutHint = ''"
                >
                  清除
                </el-button>
              </div>
              <p v-if="shortcutHint" class="shortcut-err">{{ shortcutHint }}</p>
              <p v-else-if="isSingleKeyShortcut" class="shortcut-warning">
                单键热键会在软件运行时全局拦截该按键，打字或游戏时可能受影响（建议使用 F 键或组合键）。
              </p>
            </div>
          </template>
        </div>

        <!-- 按需显示的保存条 -->
        <Transition name="savebar-pop">
          <div v-if="isDirty" class="in-pane-savebar">
            <div class="savebar-info">
              <i class="dirty-dot" />
              <span>{{ editingSaved ? '配置有未保存修改' : '请填写名称后保存新配置' }}</span>
            </div>
            <div class="savebar-actions">
              <el-button size="small" @click="discardDraft">撤销</el-button>
              <el-button size="small" type="primary" :disabled="!canSave" @click="save">
                保存配置
              </el-button>
            </div>
          </div>
        </Transition>
      </div>
    </div>
  </el-dialog>
</template>

<style scoped>
.gamma-header {
  display: flex;
  align-items: center;
  gap: 10px;
}

.header-accent {
  width: 4px;
  height: 15px;
  border-radius: 999px;
  background: var(--tarkov-gold);
}

.header-title {
  font-size: 14px;
  font-weight: 600;
  color: var(--tarkov-text-primary);
}

.header-dirty-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 2px 8px;
  border-radius: 999px;
  font-size: 11px;
  color: #fbbf24;
  background: rgba(245, 158, 11, 0.14);
  border: 1px solid rgba(245, 158, 11, 0.4);
}

.dirty-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: #f59e0b;
  display: inline-block;
  flex-shrink: 0;
}

.gamma-layout {
  display: flex;
  height: 500px;
  background: #15181e;
}

.profiles-pane {
  width: 214px;
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding: 12px;
  background: #15181e;
  border-right: 1px solid #262b36;
}

.new-profile-btn {
  height: 32px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  border-radius: 7px;
  border: 1px dashed rgba(212, 163, 89, 0.5);
  background: rgba(212, 163, 89, 0.08);
  color: var(--tarkov-gold);
  font-size: 12px;
  font-weight: 600;
  cursor: pointer;
  transition: all 0.15s ease;
}

.new-profile-btn:hover {
  background: rgba(212, 163, 89, 0.16);
  border-color: var(--tarkov-gold);
}

.profiles-list {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding-right: 2px;
}

.profile-card {
  width: 100%;
  text-align: left;
  padding: 9px 10px;
  border-radius: 8px;
  background: #1a1e26;
  border: 1px solid #262b36;
  color: var(--tarkov-text-primary);
  cursor: pointer;
  display: flex;
  flex-direction: column;
  gap: 4px;
  transition: all 0.15s ease;
}

.profile-card:hover {
  border-color: #363e4e;
}

.profile-card.is-selected {
  background: var(--tarkov-gold-soft);
  border-color: rgba(212, 163, 89, 0.55);
}

.profile-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}

.profile-name {
  font-size: 12px;
  font-weight: 600;
  color: var(--tarkov-text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.profile-card.is-selected .profile-name {
  color: var(--tarkov-gold);
}

.profile-active-tag {
  padding: 1px 6px;
  border-radius: 4px;
  font-size: 10px;
  font-weight: 600;
  color: #4ade80;
  background: rgba(34, 197, 94, 0.15);
  border: 1px solid rgba(34, 197, 94, 0.35);
  flex-shrink: 0;
}

.profile-preset-tag {
  padding: 1px 6px;
  border-radius: 4px;
  font-size: 10px;
  font-weight: 600;
  color: var(--tarkov-text-muted);
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid #323a48;
  flex-shrink: 0;
}

.profile-metrics {
  font-size: 11px;
  color: var(--tarkov-text-muted);
}

.profile-shortcut-row {
  margin-top: 2px;
}

.keycap {
  display: inline-block;
  padding: 1px 6px;
  border-radius: 4px;
  font-size: 10px;
  color: #d1d5db;
  background: #0f1115;
  border: 1px solid #2e3543;
}

.reset-gamma-btn {
  height: 32px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  border-radius: 7px;
  border: 1px solid #2a2f3a;
  background: #1a1e26;
  color: var(--tarkov-text-muted);
  font-size: 12px;
  cursor: pointer;
  transition: all 0.15s ease;
}

.reset-gamma-btn:hover:not(:disabled) {
  color: var(--tarkov-text-primary);
  border-color: #3a4252;
}

.reset-gamma-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.gamma-right {
  position: relative;
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  background: #15181e;
}

.gamma-editor {
  flex: 1;
  overflow-y: auto;
  padding: 16px 20px 20px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.gamma-editor.has-savebar {
  padding-bottom: 72px;
}

.gamma-alert {
  margin-bottom: 0;
}

.editor-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}

.editor-title-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.readonly-pill {
  padding: 1px 7px;
  border-radius: 999px;
  font-size: 10px;
  font-weight: 600;
  color: var(--tarkov-text-muted);
  background: rgba(255, 255, 255, 0.06);
  border: 1px solid #323a48;
  flex-shrink: 0;
}

.btn-icon {
  margin-right: 4px;
}

.editor-title {
  margin: 0;
  font-size: 14px;
  font-weight: 600;
  color: var(--tarkov-text-primary);
}

.editor-subtitle {
  margin: 4px 0 0;
  font-size: 12px;
  color: var(--tarkov-text-muted);
}

.editor-head-actions {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}

.meta-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}

.field-block {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.field-label {
  font-size: 12px;
  font-weight: 500;
  color: #d1d5db;
}

.preview-card {
  padding: 10px 12px;
  border-radius: 8px;
  background: #1a1e26;
  border: 1px solid #262b36;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.preview-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.reset-inline-btn {
  border: none;
  background: transparent;
  padding: 0;
  font-size: 11px;
  color: var(--tarkov-gold);
  cursor: pointer;
}

.reset-inline-btn:hover {
  text-decoration: underline;
}

.preview-ramp {
  display: grid;
  grid-template-columns: repeat(8, 1fr);
  height: 18px;
  border-radius: 5px;
  overflow: hidden;
  border: 1px solid #2a2f3a;
  transition: filter 0.1s ease;
}

.ramp-step:nth-child(1) { background: #0c0e12; }
.ramp-step:nth-child(2) { background: #1e232c; }
.ramp-step:nth-child(3) { background: #363e4b; }
.ramp-step:nth-child(4) { background: #525c6c; }
.ramp-step:nth-child(5) { background: #737e8f; }
.ramp-step:nth-child(6) { background: #9aa3b2; }
.ramp-step:nth-child(7) { background: #c5cbd6; }
.ramp-step:nth-child(8) { background: #eef1f5; }

.slider-card {
  padding: 12px 14px 6px;
  border-radius: 8px;
  background: #1a1e26;
  border: 1px solid #262b36;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.slider-card.is-readonly {
  opacity: 0.78;
}

.shortcut-input:disabled {
  opacity: 0.55;
  cursor: not-allowed;
}

.slider-row {
  display: flex;
  flex-direction: column;
  gap: 0;
}

.slider-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  font-size: 12px;
}

.slider-name {
  color: #e5e7eb;
  font-weight: 500;
}

.slider-val {
  min-width: 48px;
  text-align: center;
  padding: 1px 7px;
  border-radius: 4px;
  font-size: 11px;
  font-weight: 600;
  color: var(--tarkov-gold);
  background: var(--tarkov-gold-soft);
  border: 1px solid rgba(212, 163, 89, 0.35);
}

.shortcut-card {
  padding: 10px 14px;
  border-radius: 8px;
  background: #1a1e26;
  border: 1px solid #262b36;
  display: flex;
  flex-direction: column;
  gap: 7px;
}

.shortcut-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.shortcut-input {
  flex: 1;
  min-width: 0;
  height: 30px;
  padding: 0 10px;
  background: #0f1115;
  color: var(--tarkov-text-primary);
  border: 1px solid #2a2f3a;
  border-radius: 6px;
  font-size: 12px;
  outline: none;
  transition: border-color 0.15s ease;
}

.shortcut-input:focus {
  border-color: rgba(212, 163, 89, 0.65);
}

.shortcut-warning {
  margin: 0;
  font-size: 11px;
  line-height: 1.4;
  color: #fbbf24;
}

.shortcut-err {
  margin: 0;
  font-size: 11px;
  line-height: 1.4;
  color: var(--tarkov-status-err);
}

.in-pane-savebar {
  position: absolute;
  left: 16px;
  right: 16px;
  bottom: 14px;
  padding: 9px 12px;
  border-radius: 10px;
  background: rgba(24, 27, 34, 0.96);
  border: 1px solid rgba(212, 163, 89, 0.5);
  box-shadow: 0 12px 28px rgba(0, 0, 0, 0.5);
  backdrop-filter: blur(12px);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  z-index: 10;
}

.savebar-info {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  color: #fde68a;
}

.savebar-actions {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}

.savebar-pop-enter-active,
.savebar-pop-leave-active {
  transition: opacity 0.16s ease, transform 0.18s cubic-bezier(0.22, 1, 0.36, 1);
}

.savebar-pop-enter-from,
.savebar-pop-leave-to {
  opacity: 0;
  transform: translateY(10px) scale(0.98);
}
</style>
