<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue';
import {
  Aim,
  CircleCheck,
  Coin,
  FolderOpened,
  Refresh,
} from '@element-plus/icons-vue';
import { open } from '@tauri-apps/plugin-dialog';
import { invoke } from '@tauri-apps/api/core';
import { ElMessage } from 'element-plus';
import type {
  AppSettings,
  DetectedPaths,
  LanServerStatus,
  MapDataMode,
  MapObjectiveEntry,
  MapObjectivesCache,
  MapPointsCache,
  MapPointsCaches,
  MapPointsData,
  QuestProgressMode,
  QuestProgressStore,
} from '@/types';

type SettingsTab = 'general' | 'runtime' | 'data' | 'progress';
type TrackedKey =
  | 'playerName'
  | 'screenshotDir'
  | 'logsDir'
  | 'autoDeleteScreenshot'
  | 'maxScreenshotsKeep'
  | 'autoSwitchMapByLog'
  | 'autoCenterOnCoord'
  | 'lanShareEnabled'
  | 'lanSharePort'
  | 'mapDataGameMode'
  | 'mapDataProxy';

const TRACKED_KEYS: TrackedKey[] = [
  'playerName',
  'screenshotDir',
  'logsDir',
  'autoDeleteScreenshot',
  'maxScreenshotsKeep',
  'autoSwitchMapByLog',
  'autoCenterOnCoord',
  'lanShareEnabled',
  'lanSharePort',
  'mapDataGameMode',
  'mapDataProxy',
];

const TAB_KEYS: Record<SettingsTab, TrackedKey[]> = {
  general: ['playerName', 'screenshotDir', 'logsDir'],
  runtime: [
    'autoDeleteScreenshot',
    'maxScreenshotsKeep',
    'autoSwitchMapByLog',
    'autoCenterOnCoord',
    'lanShareEnabled',
    'lanSharePort',
  ],
  data: ['mapDataGameMode', 'mapDataProxy'],
  progress: [],
};

const props = defineProps<{
  visible: boolean;
  settings: AppSettings;
  lanStatus: LanServerStatus;
  mapPointsCaches: MapPointsCaches;
  builtInRegularPoints: Record<string, MapPointsData>;
  builtInSeasonPoints: Record<string, MapPointsData>;
  syncingMapData: boolean;
  objectivesCache: MapObjectivesCache | null;
  activeObjectives: Record<string, MapObjectiveEntry[]>;
  syncingObjectives: boolean;
  questProgress: QuestProgressStore | null;
  syncingPrereqs: boolean;
}>();

const emit = defineEmits<{
  (e: 'update:visible', val: boolean): void;
  (e: 'save', val: AppSettings): void;
  (e: 'syncMapData', payload: { gameMode: MapDataMode; proxyUrl: string }): void;
  (e: 'resetMapData', gameMode: MapDataMode): void;
  (e: 'syncObjectives', payload: { proxyUrl: string }): void;
  (e: 'resetObjectives'): void;
  (e: 'scanQuestLogs', logsDir: string): void;
  (e: 'syncSeasonPrereqs', payload: { proxyUrl: string }): void;
  (e: 'resetQuestProgress', mode: QuestProgressMode): void;
  (e: 'update:progressMode', mode: QuestProgressMode): void;
}>();

const activeTab = ref<SettingsTab>('general');
const form = reactive<AppSettings>({ ...props.settings });
const baseline = reactive<AppSettings>({ ...props.settings });

const tabs = computed(() => [
  {
    id: 'general' as SettingsTab,
    label: '常规与路径',
    icon: FolderOpened,
    dotClass: form.screenshotDir.trim() && form.logsDir.trim() ? 'is-ok' : 'is-warn',
  },
  {
    id: 'runtime' as SettingsTab,
    label: '定位与共享',
    icon: Aim,
    dotClass: form.lanShareEnabled ? 'is-info' : 'is-muted',
  },
  {
    id: 'data' as SettingsTab,
    label: '数据中心',
    icon: Coin,
    dotClass: 'is-gold',
  },
  {
    id: 'progress' as SettingsTab,
    label: '任务进度',
    icon: CircleCheck,
    dotClass: 'is-purple',
  },
]);

function isKeyDirty(key: TrackedKey): boolean {
  return form[key] !== baseline[key];
}

const dirtyCount = computed(() => {
  let n = 0;
  for (const key of TRACKED_KEYS) {
    if (isKeyDirty(key)) n++;
  }
  return n;
});

function isTabDirty(tabId: SettingsTab): boolean {
  return TAB_KEYS[tabId].some(isKeyDirty);
}

function countPoints(points: Record<string, MapPointsData>) {
  const entries = Object.values(points);
  let extracts = 0;
  let transits = 0;
  for (const item of entries) {
    extracts += item.extracts?.length ?? 0;
    transits += item.transits?.length ?? 0;
  }
  return { maps: entries.length, extracts, transits };
}

function formatUpdatedAt(cache: MapPointsCache | null): string {
  if (!cache?.updatedAt) return '内置快照';
  return formatTimeStamp(cache.updatedAt);
}

function formatTimeStamp(ts?: number): string {
  if (!ts) return '内置快照';
  const d = new Date(ts * 1000);
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

const selectedDataMode = computed<MapDataMode>(() =>
  form.mapDataGameMode === 'pvp-season' ? 'pvp-season' : 'regular'
);

const regularStats = computed(() =>
  countPoints(props.mapPointsCaches.regular?.points ?? props.builtInRegularPoints)
);
const seasonStats = computed(() =>
  countPoints(props.mapPointsCaches.pvpSeason?.points ?? props.builtInSeasonPoints)
);

const selectedCache = computed<MapPointsCache | null>(() =>
  selectedDataMode.value === 'pvp-season'
    ? props.mapPointsCaches.pvpSeason
    : props.mapPointsCaches.regular
);

const objectiveStats = computed(() => {
  let tasks = 0;
  let stories = 0;
  let events = 0;
  for (const list of Object.values(props.activeObjectives)) {
    for (const entry of list) {
      if (entry.kind === 'story') stories++;
      else if (entry.kind === 'event') events++;
      else tasks++;
    }
  }
  return { tasks, stories, events };
});

function progressStats(mode: QuestProgressMode) {
  const mp = props.questProgress?.modes?.[mode];
  if (!mp) return { completed: 0, accepted: 0, lastScannedAt: 0 };
  const set = new Set([...mp.autoCompleted, ...mp.manualCompleted]);
  for (const id of mp.manualUncompleted) set.delete(id);
  return {
    completed: set.size,
    accepted: mp.autoAccepted.length,
    lastScannedAt: mp.lastScannedAt ?? 0,
  };
}

const activeProgressMode = computed<QuestProgressMode>(
  () => props.questProgress?.activeMode ?? 'pvps'
);

const syncingAnyData = computed(() => props.syncingMapData || props.syncingObjectives);

function syncFromProps() {
  Object.assign(form, props.settings);
  Object.assign(baseline, props.settings);
}

watch(
  () => props.visible,
  (isOpen) => {
    if (isOpen) {
      syncFromProps();
    }
  }
);

watch(
  () => props.settings,
  (next) => {
    if (!props.visible || dirtyCount.value === 0) {
      Object.assign(form, next);
      Object.assign(baseline, next);
    } else {
      Object.assign(baseline, next);
    }
  },
  { deep: true }
);

async function pickDirectory(target: 'screenshotDir' | 'logsDir') {
  const selected = await open({
    directory: true,
    multiple: false,
    title: target === 'screenshotDir' ? '选择塔科夫截图目录' : '选择塔科夫 Logs 目录',
  });
  if (typeof selected === 'string') {
    form[target] = selected;
  }
}

async function autoDetect() {
  const detected = await invoke<DetectedPaths>('detect_default_paths');
  let found = 0;
  if (detected.screenshotDir) {
    form.screenshotDir = detected.screenshotDir;
    found++;
  }
  if (detected.logsDir) {
    form.logsDir = detected.logsDir;
    found++;
  }
  if (found > 0) {
    ElMessage.success('已探测并填入默认路径');
  } else {
    ElMessage.warning('未探测到默认安装路径，请手动浏览选择');
  }
}

function handleSave() {
  const snapshot = { ...form };
  emit('save', snapshot);
  Object.assign(baseline, snapshot);
  ElMessage.success('设置已保存并应用');
}

function handleDiscard() {
  Object.assign(form, baseline);
}

function handleSyncMapData() {
  emit('syncMapData', {
    gameMode: selectedDataMode.value,
    proxyUrl: form.mapDataProxy || '',
  });
}

function handleSyncObjectives() {
  emit('syncObjectives', {
    proxyUrl: form.mapDataProxy || '',
  });
}

function handleSyncAllData() {
  if (syncingAnyData.value) return;
  handleSyncMapData();
  handleSyncObjectives();
}

async function copyLanUrl(url: string) {
  try {
    await navigator.clipboard.writeText(url);
    ElMessage.success('已复制局域网访问地址');
  } catch {
    ElMessage.warning('复制失败，请手动复制');
  }
}
</script>

<template>
  <el-dialog
    :model-value="visible"
    width="720px"
    class="settings-dialog"
    :show-close="true"
    @update:model-value="emit('update:visible', $event)"
  >
    <template #header>
      <div class="settings-header">
        <span class="header-accent" aria-hidden="true" />
        <span class="header-title">系统设置</span>
        <span v-if="dirtyCount > 0" class="header-dirty-pill">
          <i class="dirty-dot" />有未保存修改
        </span>
      </div>
    </template>

    <div class="settings-layout">
      <nav class="settings-sidebar" aria-label="设置分类">
        <button
          v-for="tab in tabs"
          :key="tab.id"
          type="button"
          class="settings-nav-item"
          :class="{ 'is-active': activeTab === tab.id }"
          @click="activeTab = tab.id"
        >
          <span class="nav-label">
            <i class="nav-dot" :class="tab.dotClass" />
            <span>{{ tab.label }}</span>
          </span>
          <i v-if="isTabDirty(tab.id)" class="dirty-dot" title="此分类有未保存修改" />
        </button>
      </nav>

      <div class="settings-right">
        <div class="settings-content" :class="{ 'has-savebar': dirtyCount > 0 }">
          <!-- 常规与路径 -->
          <section v-show="activeTab === 'general'" class="settings-pane">
            <div class="pane-head">
              <h3 class="pane-title">常规与路径</h3>
              <p class="pane-subtitle">配置玩家昵称以及逃离塔科夫截图与日志目录。</p>
            </div>

            <div class="field-block">
              <label class="field-label">玩家自定义名称（显示在定位标记旁）</label>
              <el-input
                v-model="form.playerName"
                maxlength="24"
                placeholder="请输入你的昵称"
                :class="{ 'is-dirty-input': isKeyDirty('playerName') }"
              />
            </div>

            <div class="field-block">
              <div class="field-label-row">
                <span class="field-label">游戏截图目录（Screenshots）</span>
                <span class="path-state" :class="form.screenshotDir.trim() ? 'is-ok' : 'is-warn'">
                  <i class="state-dot" />{{ form.screenshotDir.trim() ? '已配置' : '未填写' }}
                </span>
              </div>
              <div class="path-row">
                <el-input
                  v-model="form.screenshotDir"
                  placeholder="例如 C:\Users\...\Documents\Escape from Tarkov\Screenshots"
                  class="mono-input"
                  :class="{ 'is-dirty-input': isKeyDirty('screenshotDir') }"
                />
                <el-button @click="pickDirectory('screenshotDir')">浏览</el-button>
              </div>
            </div>

            <div class="field-block">
              <div class="field-label-row">
                <span class="field-label">游戏日志目录（Logs，自动识别切图与任务进度）</span>
                <span class="path-state" :class="form.logsDir.trim() ? 'is-ok' : 'is-warn'">
                  <i class="state-dot" />{{ form.logsDir.trim() ? '已配置' : '未填写' }}
                </span>
              </div>
              <div class="path-row">
                <el-input
                  v-model="form.logsDir"
                  placeholder="例如 C:\Battlestate Games\Escape from Tarkov\Logs"
                  class="mono-input"
                  :class="{ 'is-dirty-input': isKeyDirty('logsDir') }"
                />
                <el-button @click="pickDirectory('logsDir')">浏览</el-button>
              </div>
            </div>

            <div class="pane-actions">
              <el-button size="small" type="primary" plain @click="autoDetect">
                自动探测默认路径
              </el-button>
            </div>
          </section>

          <!-- 定位与共享 -->
          <section v-show="activeTab === 'runtime'" class="settings-pane">
            <div class="pane-head">
              <h3 class="pane-title">定位与共享</h3>
              <p class="pane-subtitle">管理截图清理策略、视野跟随与局域网副屏访问。</p>
            </div>

            <div class="group-label">截图与视野</div>
            <div class="setting-row" :class="{ 'is-dirty': isKeyDirty('autoDeleteScreenshot') }">
              <div class="setting-row-text">
                <div class="setting-row-title">
                  <span>自动清理旧截图</span>
                  <i v-if="isKeyDirty('autoDeleteScreenshot')" class="dirty-dot" />
                </div>
                <div class="setting-row-desc">开启后可节省磁盘空间；关闭时保留所有截图文件。</div>
              </div>
              <el-switch v-model="form.autoDeleteScreenshot" />
            </div>

            <div
              v-if="form.autoDeleteScreenshot"
              class="setting-subrow"
              :class="{ 'is-dirty': isKeyDirty('maxScreenshotsKeep') }"
            >
              <span class="setting-row-desc">保留最新截图数量（设为 0 则定位后立即删除）</span>
              <el-input-number v-model="form.maxScreenshotsKeep" :min="0" :max="500" size="small" />
            </div>

            <div class="setting-row" :class="{ 'is-dirty': isKeyDirty('autoSwitchMapByLog') }">
              <div class="setting-row-text">
                <div class="setting-row-title">
                  <span>日志自动切图</span>
                  <i v-if="isKeyDirty('autoSwitchMapByLog')" class="dirty-dot" />
                </div>
                <div class="setting-row-desc">监听游戏 Logs 目录并在进入战局时自动切换至对应地图。</div>
              </div>
              <el-switch v-model="form.autoSwitchMapByLog" />
            </div>

            <div class="setting-row" :class="{ 'is-dirty': isKeyDirty('autoCenterOnCoord') }">
              <div class="setting-row-text">
                <div class="setting-row-title">
                  <span>定位居中跟随</span>
                  <i v-if="isKeyDirty('autoCenterOnCoord')" class="dirty-dot" />
                </div>
                <div class="setting-row-desc">每次收到新截图定位时，自动将视野平移至玩家位置。</div>
              </div>
              <el-switch v-model="form.autoCenterOnCoord" />
            </div>

            <div class="group-label group-label-spaced">局域网共享</div>
            <div class="setting-row" :class="{ 'is-dirty': isKeyDirty('lanShareEnabled') }">
              <div class="setting-row-text">
                <div class="setting-row-title">
                  <span>局域网副屏共享</span>
                  <i v-if="isKeyDirty('lanShareEnabled')" class="dirty-dot" />
                </div>
                <div class="setting-row-desc">开启后同一局域网设备（手机 / 平板 / 副屏）可通过浏览器实时看图。</div>
              </div>
              <el-switch v-model="form.lanShareEnabled" />
            </div>

            <div
              v-if="form.lanShareEnabled"
              class="setting-subrow setting-subrow-wrap"
              :class="{ 'is-dirty': isKeyDirty('lanSharePort') }"
            >
              <div class="lan-port-group">
                <span class="setting-row-desc">监听端口</span>
                <el-input-number v-model="form.lanSharePort" :min="1024" :max="65535" size="small" />
              </div>
              <div v-if="lanStatus.running" class="lan-url-row">
                <span class="lan-url mono-text">{{ lanStatus.url }}</span>
                <el-button size="small" @click="copyLanUrl(lanStatus.url)">复制</el-button>
              </div>
              <span v-else-if="lanStatus.error" class="lan-err">{{ lanStatus.error }}</span>
              <span v-else class="setting-row-desc">保存后将自动生成访问地址</span>
            </div>
          </section>

          <!-- 数据中心 -->
          <section v-show="activeTab === 'data'" class="settings-pane">
            <div class="pane-head-row">
              <div class="pane-head">
                <h3 class="pane-title">数据中心</h3>
                <p class="pane-subtitle">统一管理网络代理、撤离点与任务/活动数据。</p>
              </div>
              <el-button
                type="primary"
                size="small"
                :loading="syncingAnyData"
                @click="handleSyncAllData"
              >
                <el-icon v-if="!syncingAnyData" class="btn-icon"><Refresh /></el-icon>
                一键更新全部数据
              </el-button>
            </div>

            <div class="proxy-card" :class="{ 'is-dirty': isKeyDirty('mapDataProxy') }">
              <div class="setting-row-text">
                <div class="setting-row-title">
                  <span>统一网络代理（全局共用）</span>
                  <i v-if="isKeyDirty('mapDataProxy')" class="dirty-dot" />
                </div>
                <div class="setting-row-desc">地图数据、任务数据与任务链同步共用此项，国内直连可留空。</div>
              </div>
              <el-input
                v-model="form.mapDataProxy"
                class="proxy-input mono-input"
                placeholder="http://127.0.0.1:7890"
                clearable
              />
            </div>

            <div class="data-card" :class="{ 'is-dirty': isKeyDirty('mapDataGameMode') }">
              <div class="data-card-head">
                <span class="data-card-title">撤离点数据（tarkov.dev）</span>
                <el-radio-group v-model="form.mapDataGameMode" size="small">
                  <el-radio-button value="regular">永久服</el-radio-button>
                  <el-radio-button value="pvp-season">赛季服</el-radio-button>
                </el-radio-group>
              </div>

              <div class="map-mode-grid">
                <div class="mode-stat-box" :class="{ 'is-selected-regular': selectedDataMode === 'regular' }">
                  <span class="mode-stat-name">
                    永久服
                    <span class="data-badge" :class="mapPointsCaches.regular ? 'is-remote' : 'is-builtin'">
                      {{ formatUpdatedAt(mapPointsCaches.regular) }}
                    </span>
                  </span>
                  <span class="mode-stat-val mono-text">
                    {{ regularStats.extracts }} 撤离 · {{ regularStats.transits }} 转移
                  </span>
                </div>
                <div class="mode-stat-box" :class="{ 'is-selected-season': selectedDataMode === 'pvp-season' }">
                  <span class="mode-stat-name">
                    赛季服
                    <span class="data-badge" :class="mapPointsCaches.pvpSeason ? 'is-remote' : 'is-builtin'">
                      {{ formatUpdatedAt(mapPointsCaches.pvpSeason) }}
                    </span>
                  </span>
                  <span class="mode-stat-val mono-text">
                    {{ seasonStats.extracts }} 撤离 · {{ seasonStats.transits }} 转移
                  </span>
                </div>
              </div>

              <div v-if="selectedCache?.warnings?.length" class="data-warning-box">
                <div v-for="(w, i) in selectedCache.warnings" :key="i">• {{ w }}</div>
              </div>

              <div class="data-card-actions">
                <el-button
                  size="small"
                  type="primary"
                  plain
                  :loading="syncingMapData"
                  @click="handleSyncMapData"
                >
                  更新{{ selectedDataMode === 'pvp-season' ? '赛季服' : '永久服' }}撤离点
                </el-button>
                <el-button
                  size="small"
                  :disabled="!selectedCache || syncingMapData"
                  @click="emit('resetMapData', selectedDataMode)"
                >
                  恢复内置默认
                </el-button>
                <span class="instant-tag">更新即时生效</span>
              </div>
            </div>

            <div class="data-card">
              <div class="data-card-head">
                <span class="data-card-title">任务与活动数据（eftarkov.com）</span>
                <span class="data-badge" :class="objectivesCache ? 'is-remote' : 'is-builtin'">
                  {{ formatTimeStamp(objectivesCache?.updatedAt) }}
                </span>
              </div>

              <div class="obj-kpi-grid">
                <div class="obj-kpi-box">
                  <div class="obj-kpi-val mono-text">{{ objectiveStats.tasks }}</div>
                  <div class="obj-kpi-label">常规任务</div>
                </div>
                <div class="obj-kpi-box">
                  <div class="obj-kpi-val mono-text is-gold">{{ objectiveStats.stories }}</div>
                  <div class="obj-kpi-label">剧情标点</div>
                </div>
                <div class="obj-kpi-box">
                  <div class="obj-kpi-val mono-text is-event">{{ objectiveStats.events }}</div>
                  <div class="obj-kpi-label">活动 / 最新</div>
                </div>
              </div>

              <div v-if="objectivesCache?.warnings?.length" class="data-warning-box">
                <div v-for="(w, i) in objectivesCache.warnings" :key="i">• {{ w }}</div>
              </div>

              <div class="data-card-actions">
                <el-button
                  size="small"
                  type="primary"
                  plain
                  :loading="syncingObjectives"
                  @click="handleSyncObjectives"
                >
                  从 eftarkov.com 拉取
                </el-button>
                <el-button
                  size="small"
                  :disabled="!objectivesCache || syncingObjectives"
                  @click="emit('resetObjectives')"
                >
                  恢复内置任务
                </el-button>
                <span class="instant-tag">拉取即时生效</span>
              </div>
            </div>
          </section>

          <!-- 任务进度 -->
          <section v-show="activeTab === 'progress'" class="settings-pane">
            <div class="pane-head">
              <h3 class="pane-title">任务进度（PVP / PVE / PVPS）</h3>
              <p class="pane-subtitle">本页所有切换、扫描与清空操作均即时保存，无需额外点保存。</p>
            </div>

            <div class="progress-mode-grid">
              <button
                v-for="m in (['pvp', 'pve', 'pvps'] as QuestProgressMode[])"
                :key="m"
                type="button"
                class="progress-mode-card"
                :class="{ 'is-active': activeProgressMode === m }"
                @click="emit('update:progressMode', m)"
              >
                <div class="progress-mode-top">
                  <span class="progress-mode-name">{{ m.toUpperCase() }}</span>
                  <span v-if="activeProgressMode === m" class="data-badge is-gold-badge">当前</span>
                </div>
                <div class="progress-mode-nums mono-text">
                  {{ progressStats(m).completed }} 完成 · {{ progressStats(m).accepted }} 接取
                </div>
                <div class="progress-mode-time mono-text">
                  {{ progressStats(m).lastScannedAt ? formatTimeStamp(progressStats(m).lastScannedAt) : '尚未扫描' }}
                </div>
              </button>
            </div>

            <div v-if="questProgress?.seasonStartSec" class="season-info-row">
              <span class="setting-row-desc">本赛季起始（PVPS 自动过滤上赛季记录）</span>
              <span class="season-info-val mono-text">{{ formatTimeStamp(questProgress.seasonStartSec) }}</span>
            </div>

            <div class="progress-actions">
              <el-button type="primary" size="small" @click="emit('scanQuestLogs', form.logsDir)">
                <el-icon class="btn-icon"><Refresh /></el-icon>
                扫描 {{ activeProgressMode.toUpperCase() }} 日志
              </el-button>
              <el-button
                size="small"
                :loading="syncingPrereqs"
                @click="emit('syncSeasonPrereqs', { proxyUrl: form.mapDataProxy || '' })"
              >
                同步任务链/赛季
              </el-button>
              <el-button
                size="small"
                type="danger"
                plain
                class="progress-reset-btn"
                @click="emit('resetQuestProgress', activeProgressMode)"
              >
                清空 {{ activeProgressMode.toUpperCase() }}
              </el-button>
            </div>
          </section>
        </div>

        <!-- 仅在存在未保存更改时，在右侧内容区底部浮现 -->
        <Transition name="savebar-pop">
          <div v-if="dirtyCount > 0" class="in-pane-savebar">
            <div class="savebar-info">
              <i class="dirty-dot" />
              <span>有 <b class="mono-text">{{ dirtyCount }}</b> 项设置尚未保存</span>
            </div>
            <div class="savebar-actions">
              <el-button size="small" @click="handleDiscard">撤销修改</el-button>
              <el-button size="small" type="primary" @click="handleSave">保存并应用</el-button>
            </div>
          </div>
        </Transition>
      </div>
    </div>
  </el-dialog>
</template>

<style scoped>
.settings-header {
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

.settings-layout {
  display: flex;
  height: 492px;
  background: #15181e;
}

.settings-sidebar {
  width: 156px;
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  gap: 5px;
  padding: 12px;
  background: #15181e;
  border-right: 1px solid #262b36;
}

.settings-nav-item {
  width: 100%;
  height: 36px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 0 11px;
  border: 1px solid transparent;
  border-radius: var(--tarkov-radius);
  background: transparent;
  color: var(--tarkov-text-muted);
  font-size: 13px;
  text-align: left;
  cursor: pointer;
  transition: all 0.15s ease;
}

.settings-nav-item:hover {
  color: var(--tarkov-text-primary);
  background: rgba(255, 255, 255, 0.05);
}

.settings-nav-item.is-active {
  color: var(--tarkov-gold);
  background: var(--tarkov-gold-soft);
  border-color: rgba(212, 163, 89, 0.4);
  font-weight: 600;
}

.nav-label {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}

.nav-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  flex-shrink: 0;
}

.nav-dot.is-ok {
  background: #22c55e;
}

.nav-dot.is-warn {
  background: #f59e0b;
}

.nav-dot.is-info {
  background: #38bdf8;
}

.nav-dot.is-muted {
  background: #6b7280;
}

.nav-dot.is-gold {
  background: var(--tarkov-gold);
}

.nav-dot.is-purple {
  background: #a855f7;
}

.settings-right {
  position: relative;
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  background: #15181e;
}

.settings-content {
  flex: 1;
  overflow-y: auto;
  padding: 18px 20px 20px;
}

.settings-content.has-savebar {
  padding-bottom: 74px;
}

.settings-pane {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.pane-head-row {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}

.pane-head {
  margin-bottom: 4px;
}

.pane-title {
  margin: 0;
  font-size: 14px;
  font-weight: 600;
  color: var(--tarkov-text-primary);
}

.pane-subtitle {
  margin: 4px 0 0;
  font-size: 12px;
  color: var(--tarkov-text-muted);
}

.group-label {
  font-size: 11px;
  font-weight: 600;
  color: #6b7280;
  padding: 0 2px;
}

.group-label-spaced {
  margin-top: 6px;
}

.field-block {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.field-label-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.field-label {
  font-size: 12px;
  font-weight: 500;
  color: #d1d5db;
}

.path-state {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 11px;
}

.path-state.is-ok {
  color: #4ade80;
}

.path-state.is-warn {
  color: #fbbf24;
}

.state-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
}

.path-row {
  display: flex;
  gap: 8px;
  width: 100%;
}

.mono-input :deep(.el-input__inner) {
  font-family: 'JetBrains Mono', 'Cascadia Code', 'Consolas', monospace;
  font-size: 12px;
}

.is-dirty-input :deep(.el-input__wrapper) {
  box-shadow: 0 0 0 1px rgba(245, 158, 11, 0.65) inset;
}

.pane-actions {
  margin-top: 4px;
}

.setting-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 10px 14px;
  border-radius: 8px;
  background: #1a1e26;
  border: 1px solid #262b36;
  transition: border-color 0.15s ease;
}

.setting-row.is-dirty,
.setting-subrow.is-dirty,
.proxy-card.is-dirty,
.data-card.is-dirty {
  border-color: rgba(245, 158, 11, 0.55);
}

.setting-row-text {
  min-width: 0;
  flex: 1;
}

.setting-row-title {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  font-weight: 500;
  color: var(--tarkov-text-primary);
}

.setting-row-desc {
  margin-top: 2px;
  font-size: 12px;
  color: var(--tarkov-text-muted);
  line-height: 1.4;
}

.setting-subrow {
  margin-left: 16px;
  padding: 8px 12px;
  border-radius: 8px;
  background: rgba(15, 17, 21, 0.65);
  border: 1px solid var(--tarkov-border);
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}

.setting-subrow-wrap {
  flex-wrap: wrap;
}

.lan-port-group {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}

.lan-url-row {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.lan-url {
  font-size: 12px;
  color: var(--tarkov-gold);
  padding: 2px 8px;
  border-radius: 4px;
  background: var(--tarkov-gold-soft);
  border: 1px solid rgba(212, 163, 89, 0.35);
}

.lan-err {
  font-size: 12px;
  color: var(--tarkov-status-err);
}

.proxy-card {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 14px;
  border-radius: 8px;
  background: #1a1e26;
  border: 1px solid #262b36;
}

.proxy-input {
  width: 210px;
  flex-shrink: 0;
}

.data-card {
  padding: 12px 14px;
  border-radius: 8px;
  background: #1a1e26;
  border: 1px solid #262b36;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.data-card-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.data-card-title {
  font-size: 12px;
  font-weight: 600;
  color: var(--tarkov-text-primary);
}

.map-mode-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}

.mode-stat-box {
  padding: 8px 10px;
  border-radius: 6px;
  background: rgba(15, 17, 21, 0.65);
  border: 1px solid var(--tarkov-border);
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.mode-stat-box.is-selected-regular {
  border-color: rgba(34, 197, 94, 0.45);
}

.mode-stat-box.is-selected-season {
  border-color: rgba(212, 163, 89, 0.5);
}

.mode-stat-name {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--tarkov-text-muted);
}

.mode-stat-val {
  font-size: 12px;
  color: var(--tarkov-text-primary);
}

.obj-kpi-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
}

.obj-kpi-box {
  padding: 8px;
  border-radius: 6px;
  background: rgba(15, 17, 21, 0.65);
  border: 1px solid var(--tarkov-border);
  text-align: center;
}

.obj-kpi-val {
  font-size: 15px;
  font-weight: 700;
  color: var(--tarkov-text-primary);
}

.obj-kpi-val.is-gold {
  color: var(--tarkov-gold);
}

.obj-kpi-val.is-event {
  color: #fb7185;
}

.obj-kpi-label {
  font-size: 11px;
  color: var(--tarkov-text-muted);
  margin-top: 2px;
}

.data-badge {
  padding: 1px 6px;
  border-radius: 4px;
  font-size: 11px;
  font-weight: 600;
}

.data-badge.is-remote {
  color: #4ade80;
  background: rgba(34, 197, 94, 0.14);
  border: 1px solid rgba(34, 197, 94, 0.35);
}

.data-badge.is-builtin,
.data-badge.is-gold-badge {
  color: var(--tarkov-gold);
  background: var(--tarkov-gold-soft);
  border: 1px solid rgba(212, 163, 89, 0.35);
}

.data-warning-box {
  padding: 8px 10px;
  border-radius: 6px;
  background: rgba(245, 158, 11, 0.1);
  border: 1px solid rgba(245, 158, 11, 0.35);
  color: #fbbf24;
  font-size: 12px;
  line-height: 1.45;
}

.data-card-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.instant-tag {
  margin-left: auto;
  font-size: 11px;
  color: #6b7280;
}

.progress-mode-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
}

.progress-mode-card {
  text-align: left;
  padding: 11px 12px;
  border-radius: 8px;
  background: #1a1e26;
  border: 1px solid #262b36;
  cursor: pointer;
  transition: all 0.15s ease;
}

.progress-mode-card:hover {
  border-color: var(--tarkov-border-hover);
}

.progress-mode-card.is-active {
  background: var(--tarkov-gold-soft);
  border-color: rgba(212, 163, 89, 0.55);
}

.progress-mode-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}

.progress-mode-name {
  font-size: 12px;
  font-weight: 700;
  color: var(--tarkov-text-primary);
}

.progress-mode-card.is-active .progress-mode-name {
  color: var(--tarkov-gold);
}

.progress-mode-nums {
  margin-top: 8px;
  font-size: 12px;
  color: var(--tarkov-text-primary);
}

.progress-mode-time {
  margin-top: 4px;
  font-size: 11px;
  color: var(--tarkov-text-muted);
}

.season-info-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 9px 12px;
  border-radius: 8px;
  background: #1a1e26;
  border: 1px solid #262b36;
}

.season-info-val {
  font-size: 12px;
  color: var(--tarkov-text-primary);
}

.progress-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.progress-reset-btn {
  margin-left: auto;
}

.btn-icon {
  margin-right: 4px;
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
