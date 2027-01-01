<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue';
import {
  Aim,
  CircleCheck,
  Connection,
  FolderOpened,
  List,
  MapLocation,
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

type SettingsTab = 'general' | 'behavior' | 'lan' | 'mapData' | 'taskData' | 'questProgress';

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

const tabs: { id: SettingsTab; label: string; icon: typeof FolderOpened }[] = [
  { id: 'general', label: '常规与路径', icon: FolderOpened },
  { id: 'behavior', label: '定位与截图', icon: Aim },
  { id: 'lan', label: '局域网共享', icon: Connection },
  { id: 'mapData', label: '地图数据', icon: MapLocation },
  { id: 'taskData', label: '任务数据', icon: List },
  { id: 'questProgress', label: '任务进度', icon: CircleCheck },
];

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
  const d = new Date(cache.updatedAt * 1000);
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
  let locations = 0;
  for (const list of Object.values(props.activeObjectives)) {
    for (const entry of list) {
      if (entry.kind === 'story') stories++;
      else if (entry.kind === 'event') events++;
      else tasks++;
      locations += entry.locations?.length ?? 0;
    }
  }
  return { tasks, stories, events, locations };
});

function formatTimeStamp(ts?: number): string {
  if (!ts) return '内置快照';
  const d = new Date(ts * 1000);
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

function progressStats(mode: QuestProgressMode) {
  const mp = props.questProgress?.modes?.[mode];
  if (!mp) return { completed: 0, accepted: 0 };
  const set = new Set([...mp.autoCompleted, ...mp.manualCompleted]);
  for (const id of mp.manualUncompleted) set.delete(id);
  return { completed: set.size, accepted: mp.autoAccepted.length };
}

const activeProgressMode = computed<QuestProgressMode>(
  () => props.questProgress?.activeMode ?? 'pvps'
);

watch(
  () => props.visible,
  (isOpen) => {
    if (isOpen) {
      Object.assign(form, props.settings);
    }
  }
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
  if (detected.screenshotDir) {
    form.screenshotDir = detected.screenshotDir;
  }
  if (detected.logsDir) {
    form.logsDir = detected.logsDir;
  }
}

function handleSave() {
  emit('save', { ...form });
  emit('update:visible', false);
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
    title="系统设置"
    width="680px"
    class="settings-dialog"
    @update:model-value="emit('update:visible', $event)"
  >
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
          <el-icon :size="15"><component :is="tab.icon" /></el-icon>
          <span>{{ tab.label }}</span>
        </button>
      </nav>

      <div class="settings-content">
        <el-form label-position="top" size="default">
          <!-- 常规与路径 -->
          <section v-show="activeTab === 'general'" class="settings-pane">
            <h3 class="pane-title">常规与路径</h3>

            <el-form-item label="玩家自定义名称（显示在定位标记旁）">
              <el-input v-model="form.playerName" maxlength="24" placeholder="请输入你的昵称" />
            </el-form-item>

            <el-form-item label="游戏截图目录（Screenshots）">
              <div class="path-row">
                <el-input
                  v-model="form.screenshotDir"
                  placeholder="例如 C:\Users\...\Documents\Escape from Tarkov\Screenshots"
                />
                <el-button @click="pickDirectory('screenshotDir')">浏览</el-button>
              </div>
            </el-form-item>

            <el-form-item label="游戏日志目录（Logs，用于自动识别进图地图）">
              <div class="path-row">
                <el-input
                  v-model="form.logsDir"
                  placeholder="例如 C:\Battlestate Games\Escape from Tarkov\Logs"
                />
                <el-button @click="pickDirectory('logsDir')">浏览</el-button>
              </div>
            </el-form-item>

            <el-form-item>
              <el-button size="small" type="primary" plain @click="autoDetect">
                自动探测默认路径
              </el-button>
            </el-form-item>
          </section>

          <!-- 定位与截图 -->
          <section v-show="activeTab === 'behavior'" class="settings-pane">
            <h3 class="pane-title">定位与截图</h3>

            <el-form-item label="截图文件处理">
              <div class="switch-row">
                <el-switch v-model="form.autoDeleteScreenshot" />
                <span class="switch-desc">
                  开启自动清理旧截图（默认关闭，开启可节省磁盘空间）
                </span>
              </div>
            </el-form-item>

            <el-form-item v-if="form.autoDeleteScreenshot" label="允许保留最新截图数量">
              <div class="switch-row">
                <el-input-number v-model="form.maxScreenshotsKeep" :min="0" :max="500" size="small" />
                <span class="switch-desc">
                  设为 0 表示定位后立即删除；大于 0 则保留最新的 N 张截图
                </span>
              </div>
            </el-form-item>

            <el-form-item label="战局地图切换">
              <div class="switch-row">
                <el-switch v-model="form.autoSwitchMapByLog" />
                <span class="switch-desc">
                  监听游戏 Logs 目录并在进入战局时自动切换至对应地图
                </span>
              </div>
            </el-form-item>

            <el-form-item label="定位居中跟随">
              <div class="switch-row">
                <el-switch v-model="form.autoCenterOnCoord" />
                <span class="switch-desc">
                  每次收到新截图定位时，自动将视野平移至玩家位置
                </span>
              </div>
            </el-form-item>
          </section>

          <!-- 局域网共享 -->
          <section v-show="activeTab === 'lan'" class="settings-pane">
            <h3 class="pane-title">局域网共享</h3>

            <el-form-item label="局域网设备访问（手机 / 平板 / 副屏浏览器）">
              <div class="switch-row">
                <el-switch v-model="form.lanShareEnabled" />
                <span class="switch-desc">
                  开启后，同一局域网下的其他设备可通过浏览器实时查看当前地图与标点
                </span>
              </div>
            </el-form-item>

            <el-form-item v-if="form.lanShareEnabled" label="局域网访问端口与地址">
              <div class="lan-controls">
                <el-input-number v-model="form.lanSharePort" :min="1024" :max="65535" size="small" />
                <div v-if="lanStatus.running" class="lan-url-row">
                  <span class="lan-url mono-text">{{ lanStatus.url }}</span>
                  <el-button size="small" @click="copyLanUrl(lanStatus.url)">复制地址</el-button>
                </div>
                <span v-else-if="lanStatus.error" class="lan-err">{{ lanStatus.error }}</span>
                <span v-else class="switch-desc">保存设置后将自动生成局域网访问地址</span>
              </div>
            </el-form-item>
          </section>

          <!-- 地图数据 -->
          <section v-show="activeTab === 'mapData'" class="settings-pane">
            <h3 class="pane-title">地图数据（tarkov.dev）</h3>

            <div class="data-status-card">
              <div class="data-status-row">
                <span class="data-status-label">
                  永久服（regular）
                  <span class="data-badge" :class="mapPointsCaches.regular ? 'is-remote' : 'is-builtin'">
                    {{ formatUpdatedAt(mapPointsCaches.regular) }}
                  </span>
                </span>
                <span class="data-status-val mono-text">
                  {{ regularStats.extracts }} 撤离 · {{ regularStats.transits }} 转移
                </span>
              </div>
              <div class="data-status-row">
                <span class="data-status-label">
                  赛季服（pvp-season）
                  <span class="data-badge" :class="mapPointsCaches.pvpSeason ? 'is-remote' : 'is-builtin'">
                    {{ formatUpdatedAt(mapPointsCaches.pvpSeason) }}
                  </span>
                </span>
                <span class="data-status-val mono-text">
                  {{ seasonStats.extracts }} 撤离 · {{ seasonStats.transits }} 转移
                </span>
              </div>
            </div>

            <div
              v-if="selectedCache?.warnings?.length"
              class="data-warning-box"
            >
              <div v-for="(w, i) in selectedCache.warnings" :key="i">• {{ w }}</div>
            </div>

            <el-form-item label="当前使用与更新的地图类型">
              <el-radio-group v-model="form.mapDataGameMode" size="small">
                <el-radio-button value="regular">永久服</el-radio-button>
                <el-radio-button value="pvp-season">赛季服</el-radio-button>
              </el-radio-group>
            </el-form-item>

            <el-form-item label="网络代理（可选，国内拉取失败时填写）">
              <el-input
                v-model="form.mapDataProxy"
                placeholder="例如 http://127.0.0.1:7890（留空则直连）"
                clearable
              />
            </el-form-item>

            <div class="data-actions">
              <el-button
                type="primary"
                :loading="syncingMapData"
                @click="handleSyncMapData"
              >
                <el-icon v-if="!syncingMapData" class="btn-icon"><Refresh /></el-icon>
                更新{{ selectedDataMode === 'pvp-season' ? '赛季服' : '永久服' }}撤离点
              </el-button>
              <el-button
                :disabled="!selectedCache || syncingMapData"
                @click="emit('resetMapData', selectedDataMode)"
              >
                恢复内置默认
              </el-button>
            </div>

            <p class="data-note">
              永久服与赛季服使用独立文件与本地缓存（来源 <code>https://json.tarkov.dev</code>），也可直接在地图右上角悬浮胶囊一键切换。迷宫地图保留已校准的 EFTarkov 坐标。
            </p>
          </section>

          <!-- 任务数据 -->
          <section v-show="activeTab === 'taskData'" class="settings-pane">
            <h3 class="pane-title">任务数据（eftarkov.com）</h3>

            <div class="data-status-card">
              <div class="data-status-row">
                <span class="data-status-label">
                  当前数据源
                  <span class="data-badge" :class="objectivesCache ? 'is-remote' : 'is-builtin'">
                    {{ formatTimeStamp(objectivesCache?.updatedAt) }}
                  </span>
                </span>
                <span class="data-status-val mono-text">
                  {{ objectiveStats.tasks }} 任务 · {{ objectiveStats.stories }} 剧情 · {{ objectiveStats.events }} 活动
                </span>
              </div>
            </div>

            <div
              v-if="objectivesCache?.warnings?.length"
              class="data-warning-box"
            >
              <div v-for="(w, i) in objectivesCache.warnings" :key="i">• {{ w }}</div>
            </div>

            <el-form-item label="网络代理（可选，与地图数据共用，国内通常留空直连）">
              <el-input
                v-model="form.mapDataProxy"
                placeholder="例如 http://127.0.0.1:7890（留空则直连）"
                clearable
              />
            </el-form-item>

            <div class="data-actions">
              <el-button
                type="primary"
                :loading="syncingObjectives"
                @click="handleSyncObjectives"
              >
                <el-icon v-if="!syncingObjectives" class="btn-icon"><Refresh /></el-icon>
                从 eftarkov.com 拉取任务
              </el-button>
              <el-button
                :disabled="!objectivesCache || syncingObjectives"
                @click="emit('resetObjectives')"
              >
                恢复内置任务
              </el-button>
            </div>

            <p class="data-note">
              从 <code>https://www.eftarkov.com</code> 在线拉取全部 11 张地图的任务、剧情标点，以及首页「最新任务 / 活动任务」（自动保留无坐标击杀/收集类任务）。
            </p>
          </section>

          <!-- 任务进度 -->
          <section v-show="activeTab === 'questProgress'" class="settings-pane">
            <h3 class="pane-title">任务进度（日志识别 · PVP / PVE / PVPS）</h3>

            <el-form-item label="当前读取与显示的进度模式">
              <el-radio-group
                :model-value="activeProgressMode"
                size="small"
                @update:model-value="emit('update:progressMode', $event as QuestProgressMode)"
              >
                <el-radio-button value="pvp">PVP 永久服</el-radio-button>
                <el-radio-button value="pve">PVE 模式</el-radio-button>
                <el-radio-button value="pvps">PVPS 赛季服</el-radio-button>
              </el-radio-group>
            </el-form-item>

            <div class="data-status-card">
              <div v-for="m in (['pvp', 'pve', 'pvps'] as QuestProgressMode[])" :key="m" class="data-status-row">
                <span class="data-status-label">
                  {{ m.toUpperCase() }}
                  <span v-if="activeProgressMode === m" class="data-badge is-remote">当前</span>
                </span>
                <span class="data-status-val mono-text">
                  {{ progressStats(m).completed }} 完成 · {{ progressStats(m).accepted }} 接取
                </span>
              </div>
              <div v-if="questProgress?.seasonStartSec" class="data-status-row">
                <span class="data-status-label">本赛季起始（PVPS 过滤）</span>
                <span class="data-status-val mono-text">{{ formatTimeStamp(questProgress.seasonStartSec) }}</span>
              </div>
              <div v-if="questProgress?.lastScannedAt" class="data-status-row">
                <span class="data-status-label">上次扫描时间</span>
                <span class="data-status-val mono-text">{{ formatTimeStamp(questProgress.lastScannedAt) }}</span>
              </div>
            </div>

            <div class="data-actions">
              <el-button type="primary" @click="emit('scanQuestLogs', form.logsDir)">
                <el-icon class="btn-icon"><Refresh /></el-icon>
                扫描 {{ activeProgressMode.toUpperCase() }} 日志
              </el-button>
              <el-button
                :loading="syncingPrereqs"
                @click="emit('syncSeasonPrereqs', { proxyUrl: form.mapDataProxy || '' })"
              >
                同步任务链/赛季
              </el-button>
              <el-button
                @click="emit('resetQuestProgress', activeProgressMode)"
              >
                清空 {{ activeProgressMode.toUpperCase() }}
              </el-button>
            </div>

            <p class="data-note">
              通过本地 <code>Logs</code> 中的 <code>push-notifications</code> 日志识别已完成与已接取任务，并根据 <code>backend</code> 域名自动隔离 PVP / PVE / PVPS，结合赛季起始时间过滤上赛季旧记录。
            </p>
          </section>
        </el-form>
      </div>
    </div>

    <template #footer>
      <el-button @click="emit('update:visible', false)">取消</el-button>
      <el-button type="primary" @click="handleSave">保存并应用</el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.settings-layout {
  display: flex;
  gap: 18px;
  min-height: 360px;
}

.settings-sidebar {
  width: 148px;
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding-right: 12px;
  border-right: 1px solid var(--tarkov-border);
}

.settings-nav-item {
  width: 100%;
  height: 36px;
  display: inline-flex;
  align-items: center;
  gap: 8px;
  padding: 0 12px;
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

.settings-content {
  flex: 1;
  min-width: 0;
  max-height: 460px;
  overflow-y: auto;
  padding-right: 4px;
}

.pane-title {
  margin: 0 0 14px;
  font-size: 14px;
  font-weight: 600;
  color: var(--tarkov-text-primary);
}

.path-row {
  display: flex;
  gap: 8px;
  width: 100%;
}

.switch-row {
  display: flex;
  align-items: center;
  gap: 10px;
}

.switch-desc {
  font-size: 12px;
  color: var(--tarkov-text-muted);
}

.lan-controls {
  display: flex;
  flex-direction: column;
  gap: 10px;
  align-items: flex-start;
}

.lan-url-row {
  display: flex;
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

.data-status-card {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 12px 14px;
  margin-bottom: 14px;
  border-radius: var(--tarkov-radius);
  background: var(--tarkov-bg-control);
  border: 1px solid var(--tarkov-border);
}

.data-status-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  font-size: 12px;
}

.data-status-label {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  color: var(--tarkov-text-muted);
}

.data-status-val {
  color: var(--tarkov-text-primary);
}

.data-badge {
  padding: 2px 8px;
  border-radius: 4px;
  font-size: 11px;
  font-weight: 600;
}

.data-badge.is-remote {
  color: #4ade80;
  background: rgba(34, 197, 94, 0.14);
  border: 1px solid rgba(34, 197, 94, 0.35);
}

.data-badge.is-builtin {
  color: var(--tarkov-gold);
  background: var(--tarkov-gold-soft);
  border: 1px solid rgba(212, 163, 89, 0.35);
}

.data-warning-box {
  padding: 8px 12px;
  margin-bottom: 14px;
  border-radius: var(--tarkov-radius);
  background: rgba(245, 158, 11, 0.1);
  border: 1px solid rgba(245, 158, 11, 0.35);
  color: #fbbf24;
  font-size: 12px;
  line-height: 1.5;
}

.data-actions {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 6px;
}

.btn-icon {
  margin-right: 4px;
}

.data-note {
  margin: 14px 0 0;
  font-size: 12px;
  line-height: 1.55;
  color: var(--tarkov-text-muted);
}

.data-note code {
  color: var(--tarkov-gold);
  font-size: 11px;
}
</style>
