<script setup lang="ts">
import { computed, ref } from 'vue';
import {
  ArrowDown,
  Close,
  CopyDocument,
  Minus,
  Setting,
  Sunny,
  UserFilled,
} from '@element-plus/icons-vue';
import { getCurrentWindow } from '@tauri-apps/api/window';
import type { ScreenshotCoord, TarkovMapConfig, TeamRoomState, WatcherStatus } from '@/types';

const props = defineProps<{
  maps: TarkovMapConfig[];
  selectedMapId: string;
  autoSwitchMapByLog: boolean;
  autoCenterOnCoord: boolean;
  showLabels: boolean;
  showPoints: boolean;
  showPmcExtracts: boolean;
  showScavExtracts: boolean;
  latestCoord: ScreenshotCoord | null;
  watcherStatus: WatcherStatus;
  screenshotDir: string;
  teamState: TeamRoomState;
  isBrowserMode: boolean;
  lanConnected: boolean;
}>();

const emit = defineEmits<{
  (e: 'update:selectedMapId', val: string): void;
  (e: 'update:autoSwitchMapByLog', val: boolean): void;
  (e: 'update:autoCenterOnCoord', val: boolean): void;
  (e: 'update:showLabels', val: boolean): void;
  (e: 'update:showPoints', val: boolean): void;
  (e: 'update:showPmcExtracts', val: boolean): void;
  (e: 'update:showScavExtracts', val: boolean): void;
  (e: 'openSettings'): void;
  (e: 'openGamma'): void;
  (e: 'openTeam'): void;
}>();

const displayMenuOpen = ref(false);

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

const pad = (n: number) => String(n).padStart(2, '0');

const lastUpdateFull = computed(() => {
  if (!props.latestCoord) return '';
  const d = new Date(props.latestCoord.timestamp * 1000);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
});

const lastUpdateShort = computed(() => {
  if (!props.latestCoord) return '';
  const d = new Date(props.latestCoord.timestamp * 1000);
  return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
});
</script>

<template>
  <header class="top-toolbar" data-tauri-drag-region>
    <div class="toolbar-main" data-tauri-drag-region>
      <div class="toolbar-left" data-tauri-drag-region>
        <div class="brand-badge" data-tauri-drag-region>TKFMAP</div>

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

      <div v-if="latestCoord" class="toolbar-center mono-text" data-tauri-drag-region>
        <span class="coord-item update-full"><b>定位更新</b>{{ lastUpdateFull }}</span>
        <span class="coord-item update-short">{{ lastUpdateShort }}</span>
      </div>

      <div class="toolbar-right">
        <el-popover
          v-model:visible="displayMenuOpen"
          trigger="click"
          placement="bottom-end"
          :width="210"
          :show-arrow="false"
          :offset="6"
          popper-class="tkfmap-display-popover"
        >
          <template #reference>
            <button
              type="button"
              class="toolbar-chip"
              :class="{ 'is-active': displayMenuOpen }"
              :aria-expanded="displayMenuOpen"
              aria-label="地图显示选项"
            >
              <svg
                width="13"
                height="13"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                aria-hidden="true"
              >
                <line x1="4" y1="21" x2="4" y2="14" />
                <line x1="4" y1="10" x2="4" y2="3" />
                <line x1="12" y1="21" x2="12" y2="12" />
                <line x1="12" y1="8" x2="12" y2="3" />
                <line x1="20" y1="21" x2="20" y2="16" />
                <line x1="20" y1="12" x2="20" y2="3" />
                <line x1="1" y1="14" x2="7" y2="14" />
                <line x1="9" y1="8" x2="15" y2="8" />
                <line x1="17" y1="16" x2="23" y2="16" />
              </svg>
              <span>显示</span>
              <el-icon :size="11" class="caret-icon" :class="{ 'is-open': displayMenuOpen }">
                <ArrowDown />
              </el-icon>
            </button>
          </template>

          <div class="display-menu">
            <div class="display-menu-header">
              <span>地图显示层</span>
              <span v-if="latestCoord" class="display-menu-time mono-text">{{ lastUpdateShort }}</span>
            </div>

            <div class="display-menu-item">
              <span class="display-menu-label" :class="{ 'is-on': showPoints }">撤离/转移</span>
              <el-switch
                :model-value="showPoints"
                size="small"
                @update:model-value="emit('update:showPoints', Boolean($event))"
              />
            </div>

            <div v-if="showPoints" class="display-menu-sub">
              <div class="display-menu-item display-menu-subitem">
                <span class="display-menu-label display-menu-faction" :class="{ 'is-on': showPmcExtracts }">
                  <i class="faction-dot faction-pmc" />PMC 撤离
                </span>
                <el-switch
                  :model-value="showPmcExtracts"
                  size="small"
                  @update:model-value="emit('update:showPmcExtracts', Boolean($event))"
                />
              </div>
              <div class="display-menu-item display-menu-subitem">
                <span class="display-menu-label display-menu-faction" :class="{ 'is-on': showScavExtracts }">
                  <i class="faction-dot faction-scav" />Scav 撤离
                </span>
                <el-switch
                  :model-value="showScavExtracts"
                  size="small"
                  @update:model-value="emit('update:showScavExtracts', Boolean($event))"
                />
              </div>
            </div>

            <div class="display-menu-item">
              <span class="display-menu-label" :class="{ 'is-on': showLabels }">地区名</span>
              <el-switch
                :model-value="showLabels"
                size="small"
                @update:model-value="emit('update:showLabels', Boolean($event))"
              />
            </div>

            <div class="display-menu-item">
              <span class="display-menu-label" :class="{ 'is-on': autoCenterOnCoord }">居中跟随</span>
              <el-switch
                :model-value="autoCenterOnCoord"
                size="small"
                @update:model-value="emit('update:autoCenterOnCoord', Boolean($event))"
              />
            </div>
          </div>
        </el-popover>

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

.caret-icon {
  transition: transform 0.15s ease;
}

.caret-icon.is-open {
  transform: rotate(180deg);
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

.toolbar-center {
  height: 28px;
  display: inline-flex;
  align-items: center;
  gap: 8px;
  padding: 0 10px;
  font-size: 12px;
  color: var(--tarkov-text-primary);
  background: var(--tarkov-bg-control);
  border-radius: var(--tarkov-radius);
  border: 1px solid var(--tarkov-border);
  white-space: nowrap;
  flex-shrink: 1;
  min-width: 0;
}

.coord-item b {
  color: var(--tarkov-gold);
  font-weight: 600;
  margin-right: 4px;
}

.label-auto-short,
.update-short {
  display: none;
}

.display-menu {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.display-menu-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 4px 6px;
  margin-bottom: 2px;
  border-bottom: 1px solid var(--tarkov-border);
  font-size: 12px;
  color: var(--tarkov-text-muted);
}

.display-menu-time {
  color: var(--tarkov-gold);
}

.display-menu-item {
  height: 30px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 6px;
  border-radius: var(--tarkov-radius);
  transition: background-color 0.15s ease;
}

.display-menu-item:hover {
  background: rgba(255, 255, 255, 0.04);
}

.display-menu-label {
  font-size: 12px;
  color: var(--tarkov-text-muted);
}

.display-menu-label.is-on {
  color: var(--tarkov-text-primary);
}

.display-menu-sub {
  display: flex;
  flex-direction: column;
  gap: 2px;
  margin-left: 8px;
  padding-left: 8px;
  border-left: 1px solid var(--tarkov-border);
}

.display-menu-subitem {
  height: 26px;
}

.display-menu-faction {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.faction-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  display: inline-block;
  flex-shrink: 0;
}

.faction-pmc {
  background-color: #22c55e;
}

.faction-scav {
  background-color: #f59e0b;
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
@media (max-width: 1120px) {
  .update-full {
    display: none;
  }
  .update-short {
    display: inline;
  }
}

@media (max-width: 960px) {
  .toolbar-center,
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
