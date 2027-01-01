<script setup lang="ts">
import {
  Close,
  CopyDocument,
  Minus,
  Setting,
  Sunny,
  UserFilled,
} from '@element-plus/icons-vue';
import { getCurrentWindow } from '@tauri-apps/api/window';
import pkg from '../../package.json';
import type { TarkovMapConfig, TeamRoomState, WatcherStatus } from '@/types';

const appVersion = `v${pkg.version}`;

defineProps<{
  maps: TarkovMapConfig[];
  selectedMapId: string;
  autoSwitchMapByLog: boolean;
  watcherStatus: WatcherStatus;
  screenshotDir: string;
  teamState: TeamRoomState;
  isBrowserMode: boolean;
  lanConnected: boolean;
}>();

const emit = defineEmits<{
  (e: 'update:selectedMapId', val: string): void;
  (e: 'update:autoSwitchMapByLog', val: boolean): void;
  (e: 'openSettings'): void;
  (e: 'openGamma'): void;
  (e: 'openTeam'): void;
}>();

const appWindow =
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
    ? getCurrentWindow()
    : null;

function handleMinimize() {
  void appWindow?.minimize();
}

function handleToggleMaximize() {
  void appWindow?.toggleMaximize();
}

function handleClose() {
  void appWindow?.close();
}
</script>

<template>
  <header class="top-toolbar" data-tauri-drag-region>
    <div class="toolbar-main" data-tauri-drag-region>
      <div class="toolbar-left" data-tauri-drag-region>
        <div class="brand-badge mono-text" :title="`TarkovMap ${appVersion}`" data-tauri-drag-region>{{ appVersion }}</div>

        <el-select
          :model-value="selectedMapId"
          class="map-select"
          placeholder="选择地图"
          @update:model-value="emit('update:selectedMapId', $event)"
        >
          <el-option
            v-for="m in maps"
            :key="m.id"
            :label="m.nameZh"
            :value="m.id"
          />
        </el-select>

        <el-tooltip
          v-if="!isBrowserMode"
          content="开启后将根据游戏日志（含离线/PVE）自动切换进入的地图"
          placement="bottom"
        >
          <button
            type="button"
            class="toolbar-chip"
            :class="{ 'is-active': autoSwitchMapByLog }"
            :aria-label="autoSwitchMapByLog ? '日志自动切图' : '手动锁定地图'"
            @click="emit('update:autoSwitchMapByLog', !autoSwitchMapByLog)"
          >
            <span class="chip-dot" :class="autoSwitchMapByLog ? 'is-gold' : 'is-muted'" />
            <span class="label-auto-full">{{ autoSwitchMapByLog ? '日志自动切图' : '手动锁定地图' }}</span>
            <span class="label-auto-short">{{ autoSwitchMapByLog ? '自动切图' : '已锁定' }}</span>
          </button>
        </el-tooltip>

        <div v-else class="toolbar-chip is-active">
          <span class="chip-dot" :class="lanConnected ? 'is-ok' : 'is-err'" />
          <span class="chip-text-sm">{{ lanConnected ? '局域网同步中' : '局域网重连中' }}</span>
        </div>
      </div>

      <div class="toolbar-right">
        <template v-if="!isBrowserMode">
          <el-tooltip
            :content="
              watcherStatus.screenshotWatching
                ? `正在监听: ${screenshotDir}`
                : watcherStatus.screenshotError || '截图目录未就绪'
            "
            placement="bottom"
          >
            <button
              type="button"
              class="toolbar-chip"
              :aria-label="watcherStatus.screenshotWatching ? '监听中' : '路径异常'"
              @click="emit('openSettings')"
            >
              <span
                class="chip-dot"
                :class="watcherStatus.screenshotWatching ? 'is-ok' : 'is-err'"
              />
              <span class="chip-text-sm">{{ watcherStatus.screenshotWatching ? '监听中' : '路径异常' }}</span>
            </button>
          </el-tooltip>

          <el-tooltip :content="teamState.inRoom ? `房间 ${teamState.roomCode} (${teamState.memberCount}人)` : '组队共享位置'" placement="bottom">
            <button
              type="button"
              class="toolbar-chip"
              :class="{ 'is-active': teamState.inRoom }"
              aria-label="组队"
              @click="emit('openTeam')"
            >
              <el-icon :size="14"><UserFilled /></el-icon>
              <span v-if="teamState.inRoom" class="chip-text-team">
                {{ teamState.roomCode }} ({{ teamState.memberCount }}人)
              </span>
              <span v-else class="chip-text-sm">组队</span>
            </button>
          </el-tooltip>

          <el-tooltip content="小蝴蝶（显示调节）" placement="bottom">
            <button
              type="button"
              class="toolbar-chip"
              aria-label="小蝴蝶"
              @click="emit('openGamma')"
            >
              <el-icon :size="14"><Sunny /></el-icon>
              <span class="chip-text-md">小蝴蝶</span>
            </button>
          </el-tooltip>

          <el-tooltip content="设置" placement="bottom">
            <button
              type="button"
              class="toolbar-chip"
              aria-label="设置"
              @click="emit('openSettings')"
            >
              <el-icon :size="14"><Setting /></el-icon>
              <span class="chip-text-sm">设置</span>
            </button>
          </el-tooltip>
        </template>
      </div>
    </div>

    <div v-if="!isBrowserMode" class="window-controls">
      <button type="button" class="win-btn" title="最小化" @click="handleMinimize">
        <el-icon :size="13"><Minus /></el-icon>
      </button>
      <button type="button" class="win-btn" title="最大化 / 还原" @click="handleToggleMaximize">
        <el-icon :size="12"><CopyDocument /></el-icon>
      </button>
      <button type="button" class="win-btn win-btn-close" title="关闭" @click="handleClose">
        <el-icon :size="13"><Close /></el-icon>
      </button>
    </div>
  </header>
</template>

<style scoped>
.top-toolbar {
  height: 48px;
  padding: 0 10px 0 14px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  background-color: var(--tarkov-bg-panel);
  border-bottom: 1px solid var(--tarkov-border);
  flex-shrink: 0;
  z-index: 20;
}

.toolbar-main {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  overflow: hidden;
}

.toolbar-left,
.toolbar-right {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}

.brand-badge {
  height: 28px;
  display: inline-flex;
  align-items: center;
  padding: 0 10px;
  font-weight: 700;
  font-size: 12px;
  letter-spacing: 0.08em;
  color: var(--tarkov-gold);
  border: 1px solid rgba(212, 163, 89, 0.45);
  border-radius: var(--tarkov-radius);
  background: var(--tarkov-gold-soft);
  flex-shrink: 0;
}

.map-select {
  width: 128px;
  flex-shrink: 0;
}

.map-select :deep(.el-select__wrapper) {
  height: 28px;
  min-height: 28px;
  background-color: var(--tarkov-bg-control);
  box-shadow: 0 0 0 1px var(--tarkov-border) inset;
  border-radius: var(--tarkov-radius);
  font-size: 12px;
}

.map-select :deep(.el-select__wrapper:hover),
.map-select :deep(.el-select__wrapper.is-focused) {
  box-shadow: 0 0 0 1px var(--tarkov-border-hover) inset;
}

.toolbar-chip {
  height: 28px;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 0 9px;
  border-radius: var(--tarkov-radius);
  border: 1px solid var(--tarkov-border);
  background: var(--tarkov-bg-control);
  color: var(--tarkov-text-muted);
  font-size: 12px;
  cursor: pointer;
  transition: all 0.15s ease;
  white-space: nowrap;
  flex-shrink: 0;
}

.toolbar-chip:hover {
  border-color: var(--tarkov-border-hover);
  color: var(--tarkov-text-primary);
}

.toolbar-chip.is-active {
  color: var(--tarkov-gold);
  background: var(--tarkov-gold-soft);
  border-color: rgba(212, 163, 89, 0.45);
}

.chip-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  flex-shrink: 0;
}

.chip-dot.is-ok {
  background-color: var(--tarkov-status-ok);
  box-shadow: 0 0 6px var(--tarkov-status-ok);
}

.chip-dot.is-err {
  background-color: var(--tarkov-status-err);
  box-shadow: 0 0 6px var(--tarkov-status-err);
}

.chip-dot.is-gold {
  background-color: var(--tarkov-gold);
}

.chip-dot.is-muted {
  background-color: #6b7280;
}

.label-auto-short {
  display: none;
}

.window-controls {
  display: inline-flex;
  align-items: center;
  flex-shrink: 0;
  padding-left: 8px;
  border-left: 1px solid var(--tarkov-border);
  gap: 2px;
}

.win-btn {
  width: 28px;
  height: 28px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: none;
  border-radius: var(--tarkov-radius);
  background: transparent;
  color: var(--tarkov-text-muted);
  cursor: pointer;
  transition: all 0.15s ease;
}

.win-btn:hover {
  background: rgba(255, 255, 255, 0.08);
  color: var(--tarkov-text-primary);
}

.win-btn-close:hover {
  background: rgba(239, 68, 68, 0.85);
  color: #ffffff;
}

/* 响应式逐级精简次要文案，保证全窗口尺寸下核心按钮与窗口控制按钮始终可见 */
@media (max-width: 960px) {
  .label-auto-full,
  .chip-text-md {
    display: none;
  }
  .label-auto-short {
    display: inline;
  }
  .map-select {
    width: 112px;
  }
}

@media (max-width: 760px) {
  .top-toolbar {
    padding: 0 8px 0 10px;
  }
  .brand-badge,
  .label-auto-short,
  .chip-text-sm,
  .chip-text-team {
    display: none;
  }
  .map-select {
    width: 100px;
  }
  .toolbar-chip {
    padding: 0 7px;
  }
}
</style>
