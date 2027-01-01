<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { ElMessage } from 'element-plus';
import TopToolbar from '@/components/TopToolbar.vue';
import MapCanvas from '@/components/MapCanvas.vue';
import MapObjectivesPanel from '@/components/MapObjectivesPanel.vue';
import MapObjectiveDetails from '@/components/MapObjectiveDetails.vue';
import SettingsModal from '@/components/SettingsModal.vue';
import GammaModal from '@/components/GammaModal.vue';
import TeamModal from '@/components/TeamModal.vue';
import { useQuestProgress } from '@/composables/useQuestProgress';
import { useTauriEvents } from '@/composables/useTauriEvents';
import { readStorageBool, writeStorageBool } from '@/utils/storage';
import { TARKOV_MAPS, getMapById } from '@/data/maps.config';
import mapObjectives from '@/data/map-objectives.json';
import mapPointsJson from '@/data/map-points.json';
import mapPointsSeasonJson from '@/data/map-points-season.json';
import reserveObjectives from '@/data/reserve-objectives.json';
import type {
  AppSettings,
  LanServerStatus,
  LanSnapshot,
  MapDataMode,
  MapObjectiveEntry,
  MapObjectiveLocation,
  MapObjectivesCache,
  MapPointsCache,
  MapPointsCaches,
  MapPointsData,
  ScreenshotCoord,
  ServerConnectionStatus,
  ServerRoomSummary,
  TeamMemberInfo,
  TeamRoomState,
  WatcherStatus,
} from '@/types';

const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

const canvasRef = ref<InstanceType<typeof MapCanvas> | null>(null);
const settingsVisible = ref(false);
const gammaVisible = ref(false);
const teamModalVisible = ref(false);
const teamLoading = ref(false);
const namePromptVisible = ref(false);
const nameInput = ref('');
const showLabels = ref(true);
const showPoints = ref(true);
const showPmcExtractsKey = 'extracts.showPmc';
const showScavExtractsKey = 'extracts.showScav';
const showTransitsKey = 'extracts.showTransits';
const showPmcExtracts = ref(readStorageBool(showPmcExtractsKey, true));
const showScavExtracts = ref(readStorageBool(showScavExtractsKey, true));
const showTransits = ref(readStorageBool(showTransitsKey, true));
watch(showPmcExtracts, (val) => writeStorageBool(showPmcExtractsKey, val));
watch(showScavExtracts, (val) => writeStorageBool(showScavExtractsKey, val));
watch(showTransits, (val) => writeStorageBool(showTransitsKey, val));
const latestCoord = ref<ScreenshotCoord | null>(null);

const settings = ref<AppSettings>({
  playerName: '',
  lastServerAddr: '127.0.0.1:8765',
  lanShareEnabled: false,
  lanSharePort: 18765,
  mapDataProxy: '',
  mapDataGameMode: 'regular',
  screenshotDir: '',
  logsDir: '',
  autoDeleteScreenshot: false,
  maxScreenshotsKeep: 10,
  autoSwitchMapByLog: true,
  autoCenterOnCoord: true,
  lastSelectedMapId: 'customs',
});

const builtInRegularPoints = mapPointsJson as Record<string, MapPointsData>;
const builtInSeasonPoints = mapPointsSeasonJson as Record<string, MapPointsData>;
const mapPointsCaches = ref<MapPointsCaches>({ regular: null, pvpSeason: null });
const syncingMapData = ref(false);
const currentMapDataMode = computed<MapDataMode>(() =>
  settings.value.mapDataGameMode === 'pvp-season' ? 'pvp-season' : 'regular'
);
const activeMapPoints = computed<Record<string, MapPointsData>>(() =>
  currentMapDataMode.value === 'pvp-season'
    ? (mapPointsCaches.value.pvpSeason?.points ?? builtInSeasonPoints)
    : (mapPointsCaches.value.regular?.points ?? builtInRegularPoints)
);

const watcherStatus = ref<WatcherStatus>({
  screenshotWatching: false,
  logWatching: false,
});

const teamState = ref<TeamRoomState>({
  inRoom: false,
  isHost: false,
  mode: 'p2p',
  selfPeerId: '',
  roomCode: '',
  fullCode: '',
  memberCount: 0,
  members: [],
});

const serverStatus = ref<ServerConnectionStatus>({
  connected: false,
  addr: '',
});

const serverRooms = ref<ServerRoomSummary[]>([]);

const lanStatus = ref<LanServerStatus>({
  running: false,
  url: '',
});

const lanBrowserConnected = ref(false);
const lanTeammates = ref<TeamMemberInfo[]>([]);

const currentMap = computed(() => getMapById(settings.value.lastSelectedMapId));
const objectivesSidebarKey = 'objectivesSidebar.collapsed';
const objectivesCollapsed = ref(readStorageBool(objectivesSidebarKey, true));
watch(objectivesCollapsed, (collapsed) => writeStorageBool(objectivesSidebarKey, collapsed));

const builtInObjectivesByMap: Record<string, MapObjectiveEntry[]> = {
  ...mapObjectives as Record<string, MapObjectiveEntry[]>,
  reserve: reserveObjectives as MapObjectiveEntry[],
};
const objectivesCache = ref<MapObjectivesCache | null>(null);
const syncingObjectives = ref(false);
const objectivesByMap = computed<Record<string, MapObjectiveEntry[]>>(
  () => objectivesCache.value?.objectives ?? builtInObjectivesByMap
);
const objectiveEntries = computed(() => {
  const mapList = objectivesByMap.value[currentMap.value.id] ?? [];
  const globalList = objectivesByMap.value.__global__ ?? [];
  if (!globalList.length) return mapList;
  const seen = new Set(mapList.map((e) => e.id));
  return [...mapList, ...globalList.filter((e) => !seen.has(e.id))];
});

const {
  questProgress,
  syncingPrereqs,
  progressPromptVisible,
  progressPromptMode,
  progressSyncingPrompt,
  activeProgressMode,
  completedTaskIds,
  inferredCurrentMapItems,
  loadQuestProgress,
  applyQuestProgressUpdate,
  handleProgressModeChange,
  handleToggleQuestCompleted,
  handleConfirmInferred,
  handleDismissInferred,
  handleScanQuestLogs,
  handleSyncSeasonPrereqs,
  handleResetQuestProgress,
  maybePromptProgressSync,
  dismissProgressPrompt,
  confirmProgressPrompt,
} = useQuestProgress({
  isTauri,
  settings,
  objectivesByMap,
  objectiveEntries,
  persistSettings,
});
const selectedObjectives = ref<MapObjectiveLocation[] | null>([]);
const focusedObjectives = ref<MapObjectiveLocation[] | null>(null);
const detailEntry = ref<MapObjectiveEntry | null>(null);
const detailLocation = ref<MapObjectiveLocation | null>(null);
const visibleObjectives = computed(() =>
  selectedObjectives.value ?? objectiveEntries.value.flatMap((entry) => entry.locations)
);
const objectiveNameByLocationId = computed(() => {
  const map: Record<string, string> = {};
  for (const entry of objectiveEntries.value) {
    for (const loc of entry.locations) {
      map[loc.id] = entry.name;
    }
  }
  return map;
});

watch(() => currentMap.value.id, () => {
  selectedObjectives.value = [];
  focusedObjectives.value = null;
  closeObjectiveDetails();
});

function updateObjectives(locations: MapObjectiveLocation[] | null, focus: MapObjectiveLocation[] | null) {
  selectedObjectives.value = locations;
  focusedObjectives.value = focus;
}

function openObjectiveDetails(entry: MapObjectiveEntry, location: MapObjectiveLocation | null = null) {
  detailEntry.value = entry;
  detailLocation.value = location;
}

function openObjectiveLocation(locationId: string) {
  const entry = objectiveEntries.value.find((item) => item.locations.some((location) => location.id === locationId));
  if (entry) openObjectiveDetails(entry, entry.locations.find((location) => location.id === locationId));
}

function closeObjectiveDetails() {
  detailEntry.value = null;
  detailLocation.value = null;
}

const teammates = computed(() =>
  isTauri
    ? teamState.value.members.filter((m) => m.peerId !== teamState.value.selfPeerId)
    : lanTeammates.value
);

function pushLanSnapshot() {
  if (!isTauri) return;
  const snapshot: LanSnapshot = {
    mapId: settings.value.lastSelectedMapId,
    playerName: settings.value.playerName,
    latestCoord: latestCoord.value,
    teammates: teammates.value,
  };
  void invoke('update_lan_snapshot', { snapshot }).catch(() => {});
}

watch(
  [
    () => settings.value.lastSelectedMapId,
    () => settings.value.playerName,
    latestCoord,
    teammates,
  ],
  () => {
    pushLanSnapshot();
  },
  { deep: true }
);

async function syncPositionToTeam() {
  if (!isTauri || !teamState.value.inRoom) return;
  try {
    await invoke('sync_team_position', {
      playerName: settings.value.playerName || '未命名玩家',
      mapId: settings.value.lastSelectedMapId,
      x: latestCoord.value?.x ?? null,
      y: latestCoord.value?.y ?? null,
      z: latestCoord.value?.z ?? null,
    });
  } catch {
    // 忽略瞬时同步失败
  }
}

async function persistSettings(next: AppSettings) {
  settings.value = { ...next };
  if (!isTauri) return;
  try {
    watcherStatus.value = await invoke<WatcherStatus>('save_settings', { settings: next });
    void syncPositionToTeam();
  } catch (err) {
    ElMessage.error(`保存设置失败: ${String(err)}`);
  }
}

function handleMapSelect(mapId: string) {
  if (mapId !== settings.value.lastSelectedMapId) {
    latestCoord.value = null;
  }
  if (!isTauri) {
    settings.value.lastSelectedMapId = mapId;
    return;
  }
  void persistSettings({ ...settings.value, lastSelectedMapId: mapId });
}

function handleAutoSwitchToggle(val: boolean) {
  void persistSettings({ ...settings.value, autoSwitchMapByLog: val });
}

function handleAutoCenterToggle(val: boolean) {
  if (!isTauri) {
    settings.value.autoCenterOnCoord = val;
    return;
  }
  void persistSettings({ ...settings.value, autoCenterOnCoord: val });
}

function handleMapDataModeChange(mode: MapDataMode) {
  if (mode === currentMapDataMode.value) return;
  if (!isTauri) {
    settings.value.mapDataGameMode = mode;
    return;
  }
  void persistSettings({ ...settings.value, mapDataGameMode: mode });
}

async function handleSyncMapData(payload: { gameMode: MapDataMode; proxyUrl: string }) {
  if (!isTauri) return;
  syncingMapData.value = true;
  try {
    const trimmedProxy = payload.proxyUrl.trim();
    const cache = await invoke<MapPointsCache>('sync_map_points', {
      gameMode: payload.gameMode,
      proxyUrl: trimmedProxy || null,
      fallbackLabyrinth: builtInRegularPoints.labyrinth ?? null,
    });
    if (payload.gameMode === 'pvp-season') {
      mapPointsCaches.value = { ...mapPointsCaches.value, pvpSeason: cache };
    } else {
      mapPointsCaches.value = { ...mapPointsCaches.value, regular: cache };
    }
    await persistSettings({
      ...settings.value,
      mapDataGameMode: payload.gameMode,
      mapDataProxy: trimmedProxy,
    });
    const totalExtracts = Object.values(cache.points).reduce(
      (sum, item) => sum + (item.extracts?.length ?? 0),
      0
    );
    const modeLabel = payload.gameMode === 'pvp-season' ? '赛季服' : '永久服';
    ElMessage.success(`已从 tarkov.dev 更新${modeLabel} ${totalExtracts} 个撤离点`);
  } catch (err) {
    ElMessage.error(`拉取地图数据失败：${String(err)}`);
  } finally {
    syncingMapData.value = false;
  }
}

async function handleResetMapData(gameMode: MapDataMode) {
  if (!isTauri) return;
  try {
    await invoke('reset_map_points_cache', { gameMode });
    if (gameMode === 'pvp-season') {
      mapPointsCaches.value = { ...mapPointsCaches.value, pvpSeason: null };
    } else {
      mapPointsCaches.value = { ...mapPointsCaches.value, regular: null };
    }
    const modeLabel = gameMode === 'pvp-season' ? '赛季服' : '永久服';
    ElMessage.success(`已恢复${modeLabel}内置默认数据`);
  } catch (err) {
    ElMessage.error(`恢复内置数据失败：${String(err)}`);
  }
}

async function handleSyncObjectives(payload: { proxyUrl: string }) {
  if (!isTauri) return;
  syncingObjectives.value = true;
  try {
    const trimmedProxy = payload.proxyUrl.trim();
    const cache = await invoke<MapObjectivesCache>('sync_objectives_from_eftarkov', {
      proxyUrl: trimmedProxy || null,
      existing: builtInObjectivesByMap,
    });
    objectivesCache.value = cache;
    if (trimmedProxy !== settings.value.mapDataProxy) {
      await persistSettings({ ...settings.value, mapDataProxy: trimmedProxy });
    }
    let tasks = 0;
    let stories = 0;
    let events = 0;
    for (const list of Object.values(cache.objectives)) {
      for (const entry of list) {
        if (entry.kind === 'story') stories++;
        else if (entry.kind === 'event') events++;
        else tasks++;
      }
    }
    ElMessage.success(`已从 eftarkov.com 更新 ${tasks} 个任务、${stories} 个剧情、${events} 个活动`);
  } catch (err) {
    ElMessage.error(`拉取任务数据失败：${String(err)}`);
  } finally {
    syncingObjectives.value = false;
  }
}

async function handleResetObjectives() {
  if (!isTauri) return;
  try {
    await invoke('reset_objectives_cache');
    objectivesCache.value = null;
    ElMessage.success('已恢复内置默认任务与剧情数据');
  } catch (err) {
    ElMessage.error(`恢复内置任务失败：${String(err)}`);
  }
}

async function handleCreateRoom() {
  teamLoading.value = true;
  try {
    teamState.value = await invoke<TeamRoomState>('create_room', {
      playerName: settings.value.playerName || '未命名玩家',
      mapId: settings.value.lastSelectedMapId,
    });
    ElMessage.success(`P2P 房间已创建，Code: ${teamState.value.roomCode}`);
    void syncPositionToTeam();
  } catch (err) {
    ElMessage.error(`创建房间失败: ${String(err)}`);
  } finally {
    teamLoading.value = false;
  }
}

async function handleJoinRoom(code: string) {
  teamLoading.value = true;
  try {
    teamState.value = await invoke<TeamRoomState>('join_room', {
      code,
      playerName: settings.value.playerName || '未命名玩家',
      mapId: settings.value.lastSelectedMapId,
    });
    ElMessage.success('已成功加入 P2P 房间');
    void syncPositionToTeam();
  } catch (err) {
    ElMessage.error(`加入房间失败: ${String(err)}`);
  } finally {
    teamLoading.value = false;
  }
}

async function handleLeaveRoom() {
  teamLoading.value = true;
  try {
    teamState.value = await invoke<TeamRoomState>('leave_room');
    ElMessage.info('已退出组队房间');
  } catch (err) {
    ElMessage.error(`退出房间失败: ${String(err)}`);
  } finally {
    teamLoading.value = false;
  }
}

async function handleServerConnect(addr: string) {
  teamLoading.value = true;
  try {
    serverStatus.value = await invoke<ServerConnectionStatus>('server_connect', { addr });
    void persistSettings({ ...settings.value, lastServerAddr: addr.trim() });
    ElMessage.success('已连接到联机服务器');
  } catch (err) {
    ElMessage.error(String(err));
  } finally {
    teamLoading.value = false;
  }
}

async function handleServerDisconnect() {
  await invoke('server_disconnect');
  ElMessage.info('已断开服务器连接');
}

async function handleServerRefreshRooms() {
  try {
    await invoke('server_list_rooms');
  } catch (err) {
    ElMessage.warning(String(err));
  }
}

async function handleServerCreateRoom(payload: { roomName: string; passcode: string }) {
  teamLoading.value = true;
  try {
    await invoke('server_create_room', {
      roomName: payload.roomName,
      passcode: payload.passcode,
      playerName: settings.value.playerName || '未命名玩家',
      mapId: settings.value.lastSelectedMapId,
    });
  } catch (err) {
    ElMessage.error(String(err));
  } finally {
    teamLoading.value = false;
  }
}

async function handleServerJoinRoom(payload: { roomId: string; passcode: string }) {
  teamLoading.value = true;
  try {
    await invoke('server_join_room', {
      roomId: payload.roomId,
      passcode: payload.passcode,
      playerName: settings.value.playerName || '未命名玩家',
      mapId: settings.value.lastSelectedMapId,
    });
  } catch (err) {
    ElMessage.error(String(err));
  } finally {
    teamLoading.value = false;
  }
}

useTauriEvents({
  onScreenshotCoord(payload) {
    latestCoord.value = payload;
    void syncPositionToTeam();
  },
  onMapDetected(payload) {
    if (!settings.value.autoSwitchMapByLog) return;
    if (payload.mapId && payload.mapId !== settings.value.lastSelectedMapId) {
      const target = getMapById(payload.mapId);
      latestCoord.value = null;
      void persistSettings({ ...settings.value, lastSelectedMapId: target.id });
      ElMessage.success(`已自动切换至地图: ${target.nameZh}`);
    }
  },
  onWatcherError(payload) {
    ElMessage.warning(payload.message);
  },
  onTeamStateUpdated(payload) {
    const justJoined = !teamState.value.inRoom && payload.inRoom;
    teamState.value = payload;
    if (justJoined) {
      void syncPositionToTeam();
    }
  },
  onTeamRoomClosed(reason) {
    ElMessage.warning(reason);
  },
  onServerConnectionChanged(payload) {
    serverStatus.value = payload;
  },
  onServerRoomsUpdated(payload) {
    serverRooms.value = payload;
  },
  onServerError(message) {
    ElMessage.error(message);
  },
  onLanStatusChanged(payload) {
    lanStatus.value = payload;
  },
  onQuestProgressUpdated(payload) {
    applyQuestProgressUpdate(payload);
  },
});

let lanWs: WebSocket | null = null;
let lanReconnectTimer: number | null = null;
let unmounted = false;

function connectLanBrowserWs() {
  if (unmounted || isTauri) return;
  const proto = location.protocol === 'https:' ? 'wss:' : 'ws:';
  lanWs = new WebSocket(`${proto}//${location.host}/ws`);

  lanWs.onopen = () => {
    lanBrowserConnected.value = true;
  };

  lanWs.onmessage = (event) => {
    try {
      const snap = JSON.parse(String(event.data)) as LanSnapshot;
      if (snap.mapId) {
        settings.value.lastSelectedMapId = snap.mapId;
      }
      settings.value.playerName = snap.playerName ?? '';
      latestCoord.value = snap.latestCoord ?? null;
      lanTeammates.value = snap.teammates ?? [];
    } catch {
      // ignore invalid frame
    }
  };

  lanWs.onclose = () => {
    lanBrowserConnected.value = false;
    if (!unmounted) {
      lanReconnectTimer = window.setTimeout(connectLanBrowserWs, 3000);
    }
  };
}

onMounted(async () => {
  if (!isTauri) {
    connectLanBrowserWs();
    return;
  }

  try {
    settings.value = await invoke<AppSettings>('get_settings');
    watcherStatus.value = await invoke<WatcherStatus>('get_watcher_status');
    teamState.value = await invoke<TeamRoomState>('get_team_state');
    serverStatus.value = await invoke<ServerConnectionStatus>('server_get_status');
    lanStatus.value = await invoke<LanServerStatus>('get_lan_status');
    mapPointsCaches.value = await invoke<MapPointsCaches>('get_map_points_caches');
    objectivesCache.value = await invoke<MapObjectivesCache | null>('get_objectives_cache');
    await loadQuestProgress();
    pushLanSnapshot();
    if (!settings.value.playerName?.trim()) {
      namePromptVisible.value = true;
    } else {
      maybePromptProgressSync();
    }
  } catch (err) {
    ElMessage.error(`初始化状态失败: ${String(err)}`);
  }
});

onUnmounted(() => {
  unmounted = true;
  if (lanReconnectTimer !== null) {
    clearTimeout(lanReconnectTimer);
  }
  lanWs?.close();
});

async function submitInitialName() {
  const trimmed = nameInput.value.trim();
  if (!trimmed) {
    ElMessage.warning('请输入一个自定义名称');
    return;
  }
  await persistSettings({ ...settings.value, playerName: trimmed });
  namePromptVisible.value = false;
  maybePromptProgressSync();
}
</script>

<template>
  <div class="app-shell">
    <TopToolbar
      :maps="TARKOV_MAPS"
      :selected-map-id="settings.lastSelectedMapId"
      :auto-switch-map-by-log="settings.autoSwitchMapByLog"
      :watcher-status="watcherStatus"
      :screenshot-dir="settings.screenshotDir"
      :team-state="teamState"
      :is-browser-mode="!isTauri"
      :lan-connected="lanBrowserConnected"
      @update:selected-map-id="handleMapSelect"
      @update:auto-switch-map-by-log="handleAutoSwitchToggle"
      @open-settings="settingsVisible = true"
      @open-gamma="gammaVisible = true"
      @open-team="teamModalVisible = true"
    />

    <main class="map-workspace">
      <MapObjectivesPanel
        v-if="currentMap.id in objectivesByMap"
        :key="currentMap.id"
        v-model:collapsed="objectivesCollapsed"
        :map-id="currentMap.id"
        :entries="objectiveEntries"
        :progress-mode="activeProgressMode"
        :completed-ids="completedTaskIds"
        :inferred-items="inferredCurrentMapItems"
        @select="updateObjectives"
        @details="openObjectiveDetails"
        @update:progress-mode="handleProgressModeChange"
        @toggle-completed="handleToggleQuestCompleted"
        @confirm-inferred="handleConfirmInferred"
        @dismiss-inferred="handleDismissInferred"
      />
      <MapCanvas
        ref="canvasRef"
        :map-config="currentMap"
        :latest-coord="latestCoord"
        :auto-center="settings.autoCenterOnCoord"
        :show-labels="showLabels"
        :show-points="showPoints"
        :show-pmc-extracts="showPmcExtracts"
        :show-scav-extracts="showScavExtracts"
        :show-transits="showTransits"
        :map-data-mode="currentMapDataMode"
        :map-points="activeMapPoints"
        :objectives-panel-open="currentMap.id in objectivesByMap && !objectivesCollapsed"
        :player-name="settings.playerName"
        :teammates="teammates"
        :objective-locations="visibleObjectives"
        :objective-names="objectiveNameByLocationId"
        :focused-objectives="focusedObjectives"
        @update:auto-center="handleAutoCenterToggle"
        @update:show-labels="showLabels = $event"
        @update:show-points="showPoints = $event"
        @update:show-pmc-extracts="showPmcExtracts = $event"
        @update:show-scav-extracts="showScavExtracts = $event"
        @update:show-transits="showTransits = $event"
        @update:map-data-mode="handleMapDataModeChange"
        @objective-details="openObjectiveLocation"
      />
    </main>

    <MapObjectiveDetails
      :entry="detailEntry"
      :location="detailLocation"
      @close="closeObjectiveDetails"
      @select="detailLocation = $event"
    />

    <GammaModal v-if="isTauri" v-model:visible="gammaVisible" />

    <SettingsModal
      v-if="isTauri"
      v-model:visible="settingsVisible"
      :settings="settings"
      :lan-status="lanStatus"
      :map-points-caches="mapPointsCaches"
      :built-in-regular-points="builtInRegularPoints"
      :built-in-season-points="builtInSeasonPoints"
      :syncing-map-data="syncingMapData"
      :objectives-cache="objectivesCache"
      :active-objectives="objectivesByMap"
      :syncing-objectives="syncingObjectives"
      :quest-progress="questProgress"
      :syncing-prereqs="syncingPrereqs"
      @save="persistSettings"
      @sync-map-data="handleSyncMapData"
      @reset-map-data="handleResetMapData"
      @sync-objectives="handleSyncObjectives"
      @reset-objectives="handleResetObjectives"
      @scan-quest-logs="handleScanQuestLogs"
      @sync-season-prereqs="handleSyncSeasonPrereqs"
      @reset-quest-progress="handleResetQuestProgress"
      @update:progress-mode="handleProgressModeChange"
    />

    <TeamModal
      v-if="isTauri"
      v-model:visible="teamModalVisible"
      :team-state="teamState"
      :server-status="serverStatus"
      :server-rooms="serverRooms"
      :default-server-addr="settings.lastServerAddr"
      :loading="teamLoading"
      @create-room="handleCreateRoom"
      @join-room="handleJoinRoom"
      @leave-room="handleLeaveRoom"
      @server-connect="handleServerConnect"
      @server-disconnect="handleServerDisconnect"
      @server-refresh-rooms="handleServerRefreshRooms"
      @server-create-room="handleServerCreateRoom"
      @server-join-room="handleServerJoinRoom"
    />

    <el-dialog
      v-if="isTauri"
      v-model="progressPromptVisible"
      title="同步本地任务进度"
      width="430px"
      :close-on-click-modal="false"
    >
      <p class="prompt-desc">
        检测到尚未读取过本地游戏日志中的任务进度。是否立即扫描 <code>{{ settings.logsDir }}</code> 并自动隐藏已完成任务？
      </p>
      <div class="progress-prompt-modes">
        <el-radio-group v-model="progressPromptMode">
          <el-radio-button value="pvp">PVP 永久服</el-radio-button>
          <el-radio-button value="pve">PVE 模式</el-radio-button>
          <el-radio-button value="pvps">PVPS 赛季服</el-radio-button>
        </el-radio-group>
      </div>
      <p class="prompt-hint">
        将按日志域名自动隔离三种模式，并过滤 PVPS 上赛季旧记录；后续也可在「设置 → 任务进度」随时重扫或切换。
      </p>
      <template #footer>
        <el-button :disabled="progressSyncingPrompt" @click="dismissProgressPrompt">暂不同步</el-button>
        <el-button type="primary" :loading="progressSyncingPrompt" @click="confirmProgressPrompt">
          立即同步
        </el-button>
      </template>
    </el-dialog>

    <el-dialog
      v-if="isTauri"
      v-model="namePromptVisible"
      title="欢迎使用 TarkovMap"
      width="400px"
      :close-on-click-modal="false"
      :close-on-press-escape="false"
      :show-close="false"
    >
      <p class="prompt-desc">请输入你的自定义名称，截图定位与组队时将显示在位置标记旁：</p>
      <el-input
        v-model="nameInput"
        maxlength="24"
        placeholder="例如：塔科夫老兵"
        autofocus
        @keyup.enter="submitInitialName"
      />
      <template #footer>
        <el-button type="primary" @click="submitInitialName">确认并进入</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.app-shell {
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.map-workspace {
  position: relative;
  flex: 1;
  min-height: 0;
  width: 100%;
  overflow: hidden;
  display: flex;
}

.prompt-desc {
  margin: 0 0 12px;
  font-size: 13px;
  color: var(--tarkov-text-muted);
}

.prompt-desc code {
  color: var(--tarkov-gold);
  font-size: 12px;
  word-break: break-all;
}

.progress-prompt-modes {
  display: flex;
  justify-content: center;
  margin: 14px 0 12px;
}

.prompt-hint {
  margin: 0;
  font-size: 12px;
  line-height: 1.5;
  color: var(--tarkov-text-muted);
}
</style>
