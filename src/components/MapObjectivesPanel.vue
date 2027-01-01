<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import type {
  InferredQuestItem,
  MapObjectiveEntry,
  MapObjectiveLocation,
  QuestProgressMode,
} from '@/types';

interface SavedPanelState {
  selected: Record<string, string[]>;
  closedGroups: string[];
  onlySelected: boolean;
}

const props = defineProps<{
  mapId: string;
  entries: MapObjectiveEntry[];
  progressMode: QuestProgressMode;
  completedIds: Set<string>;
  inferredItems: InferredQuestItem[];
}>();
const collapsed = defineModel<boolean>('collapsed', { required: true });
const emit = defineEmits<{
  select: [locations: MapObjectiveLocation[] | null, focus: MapObjectiveLocation[] | null];
  details: [entry: MapObjectiveEntry];
  'update:progressMode': [mode: QuestProgressMode];
  toggleCompleted: [taskId: string, completed: boolean];
  confirmInferred: [taskIds: string[]];
  dismissInferred: [taskIds: string[]];
}>();

const hideCompletedKey = 'tkfmap.objectives.hideCompleted';
const hideCompleted = ref(true);
try {
  hideCompleted.value = localStorage.getItem(hideCompletedKey) !== 'false';
} catch {
  // Keep default.
}
watch(hideCompleted, (val) => {
  try {
    localStorage.setItem(hideCompletedKey, String(val));
  } catch {
    // Ignore storage error.
  }
  emit('select', getEffectiveVisibleLocations(), null);
});
const inferredOpen = ref(false);

const TRADER_COLORS: Record<string, string> = {
  Prapor: '#ef4444',
  Therapist: '#38bdf8',
  Fence: '#a78bfa',
  Skier: '#fb7185',
  Peacekeeper: '#22c55e',
  Mechanic: '#f59e0b',
  Ragman: '#2dd4bf',
  Jaeger: '#84cc16',
  Lightkeeper: '#fde047',
  Ref: '#f472b6',
  'BTR Driver': '#60a5fa',
  活动: '#fb7185',
  剧情: '#d4a359',
};

const TRADER_ORDER = [
  'Prapor',
  'Therapist',
  'Skier',
  'Peacekeeper',
  'Mechanic',
  'Ragman',
  'Jaeger',
  'Fence',
  'Lightkeeper',
  'Ref',
  'BTR Driver',
];

const query = ref('');
const onlySelected = ref(false);
const activeTab = ref<MapObjectiveEntry['kind']>('task');
const selected = ref(new Map<string, MapObjectiveLocation[]>());
const closedGroups = ref(new Set<string>());
const storageKey = computed(() => `tkfmap.objectives.state.v1.${props.mapId}`);
let isRestoring = false;

function persistState() {
  if (isRestoring) return;
  try {
    const selectedObj: Record<string, string[]> = {};
    for (const [entryId, locs] of selected.value.entries()) {
      selectedObj[entryId] = locs.map((l) => l.id);
    }
    const payload: SavedPanelState = {
      selected: selectedObj,
      closedGroups: [...closedGroups.value],
      onlySelected: onlySelected.value,
    };
    localStorage.setItem(storageKey.value, JSON.stringify(payload));
  } catch {
    // Keep the state for the current session when storage is unavailable.
  }
}

function restoreState() {
  isRestoring = true;
  try {
    const raw = localStorage.getItem(storageKey.value);
    if (!raw) return;
    const parsed = JSON.parse(raw) as Partial<SavedPanelState>;
    if (Array.isArray(parsed.closedGroups)) {
      closedGroups.value = new Set(parsed.closedGroups.filter((g) => typeof g === 'string'));
    }
    if (typeof parsed.onlySelected === 'boolean') {
      onlySelected.value = parsed.onlySelected;
    }
    if (parsed.selected && typeof parsed.selected === 'object') {
      const next = new Map<string, MapObjectiveLocation[]>();
      const entryById = new Map(props.entries.map((e) => [e.id, e]));
      for (const [entryId, visibleIds] of Object.entries(parsed.selected)) {
        const entry = entryById.get(entryId);
        if (!entry || !Array.isArray(visibleIds)) continue;
        const allowed = new Set(visibleIds);
        next.set(
          entryId,
          entry.locations.filter((loc) => allowed.has(loc.id))
        );
      }
      selected.value = next;
      emit('select', getEffectiveVisibleLocations(), null);
    }
  } catch {
    // Ignore corrupted cache entries.
  } finally {
    isRestoring = false;
  }
}

onMounted(() => {
  restoreState();
});

watch(
  () => props.entries,
  () => {
    restoreState();
  }
);

watch(onlySelected, () => {
  persistState();
});

function isEntryCompleted(entryId: string): boolean {
  return props.completedIds.has(entryId);
}

function getEffectiveVisibleLocations(): MapObjectiveLocation[] {
  const out: MapObjectiveLocation[] = [];
  for (const [entryId, locs] of selected.value.entries()) {
    if (hideCompleted.value && props.completedIds.has(entryId)) continue;
    out.push(...locs);
  }
  return out;
}

const taskCount = computed(() =>
  props.entries.filter((e) => e.kind === 'task' && (!hideCompleted.value || !props.completedIds.has(e.id))).length
);
const storyCount = computed(() =>
  props.entries.filter((e) => e.kind === 'story' && (!hideCompleted.value || !props.completedIds.has(e.id))).length
);
const eventCount = computed(() =>
  props.entries.filter((e) => e.kind === 'event' && (!hideCompleted.value || !props.completedIds.has(e.id))).length
);

const selectedPinCount = computed(() => getEffectiveVisibleLocations().length);

function groupNameFor(entry: MapObjectiveEntry): string {
  if (entry.kind === 'story') return '剧情';
  return entry.trader?.trim() || (entry.kind === 'event' ? '活动' : '未分类');
}

function traderColor(group: string): string {
  return TRADER_COLORS[group] ?? '#d4a359';
}

function floorBadge(floor: string): string {
  if (floor === '-1') return 'B1';
  if (floor === '-2') return 'B2';
  return `${floor}F`;
}

const visibleEntries = computed(() => {
  const keyword = query.value.trim().toLowerCase();
  return props.entries.filter((entry) => {
    if (entry.kind !== activeTab.value) return false;
    if (hideCompleted.value && props.completedIds.has(entry.id)) return false;
    if (onlySelected.value && !selected.value.has(entry.id)) return false;
    if (!keyword) return true;
    return [
      entry.name,
      entry.trader,
      entry.search,
      ...(entry.objectives ?? []),
      ...entry.locations.map((location) => location.title),
    ].some((text) => text?.toLowerCase().includes(keyword));
  });
});

const groupedEntries = computed(() => {
  const map = new Map<string, MapObjectiveEntry[]>();
  for (const entry of visibleEntries.value) {
    const key = groupNameFor(entry);
    const bucket = map.get(key);
    if (bucket) bucket.push(entry);
    else map.set(key, [entry]);
  }
  const keys = [...map.keys()].sort((a, b) => {
    if (a === '未分类') return 1;
    if (b === '未分类') return -1;
    const ia = TRADER_ORDER.indexOf(a);
    const ib = TRADER_ORDER.indexOf(b);
    if (ia !== -1 && ib !== -1) return ia - ib;
    if (ia !== -1) return -1;
    if (ib !== -1) return 1;
    return a.localeCompare(b);
  });
  return keys.map((group) => {
    const items = map.get(group) ?? [];
    const selectedCount = items.filter((item) => selected.value.has(item.id)).length;
    return {
      group,
      color: traderColor(group),
      items,
      selectedCount,
    };
  });
});

const allGroupsClosed = computed(
  () =>
    groupedEntries.value.length > 0 &&
    groupedEntries.value.every((g) => closedGroups.value.has(g.group))
);

function toggleAllGroups() {
  const next = new Set(closedGroups.value);
  if (allGroupsClosed.value) {
    for (const g of groupedEntries.value) next.delete(g.group);
  } else {
    for (const g of groupedEntries.value) next.add(g.group);
  }
  closedGroups.value = next;
  persistState();
}

function toggleGroup(group: string) {
  const next = new Set(closedGroups.value);
  if (next.has(group)) next.delete(group);
  else next.add(group);
  closedGroups.value = next;
  persistState();
}

watch(
  () => props.completedIds,
  () => {
    emit('select', getEffectiveVisibleLocations(), null);
  }
);

function clearSelection() {
  onlySelected.value = false;
  selected.value.clear();
  persistState();
  emit('select', [], null);
}

function updateSelection(focus: MapObjectiveLocation[] | null) {
  persistState();
  emit('select', getEffectiveVisibleLocations(), focus);
}

function isLocationVisible(entryId: string, locationId: string): boolean {
  const locs = selected.value.get(entryId);
  if (!locs) return false;
  return locs.some((loc) => loc.id === locationId);
}

function toggleEntry(entry: MapObjectiveEntry) {
  if (selected.value.delete(entry.id)) {
    updateSelection(null);
    return;
  }
  selected.value.set(entry.id, [...entry.locations]);
  // 选中任务时不再自动放大/平移地图
  updateSelection(null);
}

function toggleLocation(entry: MapObjectiveEntry, location: MapObjectiveLocation) {
  const current = selected.value.get(entry.id) ?? [];
  const exists = current.some((loc) => loc.id === location.id);
  const next = exists
    ? current.filter((loc) => loc.id !== location.id)
    : [...current, location];
  selected.value.set(entry.id, next);
  updateSelection(null);
}
</script>

<template>
  <Transition name="pill-fade">
    <button
      v-if="collapsed"
      class="floating-pill"
      type="button"
      :aria-expanded="false"
      aria-label="展开战局任务板"
      @click="collapsed = false"
      @wheel.stop
    >
      <svg
        width="14"
        height="14"
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        stroke-width="2"
        stroke-linecap="round"
        stroke-linejoin="round"
        class="pill-icon"
        aria-hidden="true"
      >
        <path d="M9 11l3 3L22 4" />
        <path d="M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11" />
      </svg>
      <span class="pill-text">任务 / 剧情</span>
      <span v-if="selected.size" class="count-badge is-active mono-text">已选 {{ selected.size }}</span>
      <span v-else-if="entries.length" class="count-badge mono-text">{{ entries.length }}</span>
    </button>
  </Transition>

  <Transition name="drawer-slide">
    <aside v-if="!collapsed" class="objectives-panel" aria-label="战局任务板" @wheel.stop>
      <header class="panel-header">
        <div class="header-title">
          <span class="title-accent" aria-hidden="true" />
          <strong>战局任务板</strong>
          <span v-if="selected.size" class="count-badge is-active mono-text" :title="`已激活 ${selected.size} 项`">{{ selected.size }}</span>
        </div>
        <div class="header-actions">
          <button
            v-if="groupedEntries.length"
            type="button"
            class="mini-action-btn"
            :title="allGroupsClosed ? '展开全部商人分组' : '收起全部商人分组'"
            @click="toggleAllGroups"
          >
            {{ allGroupsClosed ? '全展开' : '全收起' }}
          </button>
          <button
            class="toggle"
            type="button"
            :aria-expanded="true"
            aria-label="收起任务侧栏"
            title="收起任务侧栏"
            @click="collapsed = true"
          >
            <svg
              width="14"
              height="14"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              stroke-width="2"
              stroke-linecap="round"
              stroke-linejoin="round"
              aria-hidden="true"
            >
              <path d="M15 18l-6-6 6-6" />
            </svg>
          </button>
        </div>
      </header>

      <div class="panel-tools">
        <div class="progress-mode-row">
          <div class="progress-modes" role="group" aria-label="任务进度模式">
            <button
              v-for="m in (['pvp', 'pve', 'pvps'] as QuestProgressMode[])"
              :key="m"
              type="button"
              class="pm-btn"
              :class="{ 'is-active': progressMode === m }"
              :aria-pressed="progressMode === m"
              @click="emit('update:progressMode', m)"
            >
              {{ m.toUpperCase() }}
            </button>
          </div>
          <button
            type="button"
            class="only-selected-btn hide-done-btn"
            :class="{ 'is-done-on': hideCompleted }"
            :aria-pressed="hideCompleted"
            title="根据日志与手动记录默认隐藏已完成任务"
            @click="hideCompleted = !hideCompleted"
          >
            <i class="status-dot" />隐藏已完成
          </button>
        </div>

        <el-input
          v-model="query"
          clearable
          size="small"
          placeholder="搜索任务 / 剧情 / 商人…"
          aria-label="搜索任务或剧情"
          class="search-input"
        />

        <div class="filter-bar">
          <div class="kind-tabs" role="tablist" aria-label="类型切换">
            <button
              type="button"
              role="tab"
              class="kind-btn"
              :class="{ 'is-active': activeTab === 'story' }"
              :aria-selected="activeTab === 'story'"
              @click="activeTab = 'story'"
            >
              剧情 <span class="tab-count mono-text">{{ storyCount }}</span>
            </button>
            <button
              type="button"
              role="tab"
              class="kind-btn"
              :class="{ 'is-active': activeTab === 'task' }"
              :aria-selected="activeTab === 'task'"
              @click="activeTab = 'task'"
            >
              任务 <span class="tab-count mono-text">{{ taskCount }}</span>
            </button>
            <button
              type="button"
              role="tab"
              class="kind-btn"
              :class="{ 'is-active is-event': activeTab === 'event' }"
              :aria-selected="activeTab === 'event'"
              @click="activeTab = 'event'"
            >
              活动 <span class="tab-count mono-text">{{ eventCount }}</span>
            </button>
          </div>

          <button
            type="button"
            class="only-selected-btn"
            :class="{ 'is-on': onlySelected }"
            :aria-pressed="onlySelected"
            @click="onlySelected = !onlySelected"
          >
            <i class="status-dot" />只看已选
          </button>
        </div>
      </div>

      <div v-if="inferredItems.length" class="inferred-banner">
        <div class="inferred-header">
          <span class="inferred-text">推断 <b>{{ inferredItems.length }}</b> 个前置已完成</span>
          <div class="inferred-actions">
            <button type="button" class="inf-btn" @click="inferredOpen = !inferredOpen">
              {{ inferredOpen ? '收起' : '查看' }}
            </button>
            <button
              type="button"
              class="inf-btn is-primary"
              @click="emit('confirmInferred', inferredItems.map((i) => i.id))"
            >
              全部完成
            </button>
            <button
              type="button"
              class="inf-btn"
              @click="emit('dismissInferred', inferredItems.map((i) => i.id))"
            >
              忽略
            </button>
          </div>
        </div>
        <div v-if="inferredOpen" class="inferred-list">
          <div v-for="item in inferredItems" :key="item.id" class="inferred-row">
            <div class="inferred-info">
              <span class="inferred-name">{{ item.name }}</span>
              <small class="inferred-from">推断自：{{ item.fromName }}</small>
            </div>
            <div class="inferred-row-actions">
              <button type="button" class="inf-btn is-primary" @click="emit('confirmInferred', [item.id])">✓</button>
              <button type="button" class="inf-btn" @click="emit('dismissInferred', [item.id])">×</button>
            </div>
          </div>
        </div>
      </div>

      <div class="panel-list">
        <p v-if="!groupedEntries.length" class="status">
          {{
            onlySelected
              ? '当前没有已选条目，可关闭「只看已选」后勾选。'
              : activeTab === 'event' && !query.trim()
                ? '暂无活动/最新任务，请在「设置 → 任务数据」点击拉取更新。'
                : query.trim()
                  ? `没有匹配的${activeTab === 'story' ? '剧情' : activeTab === 'event' ? '活动任务' : '任务'}。`
                  : `此地图暂无${activeTab === 'story' ? '剧情' : activeTab === 'event' ? '活动任务' : '任务'}数据。`
          }}
        </p>

        <div
          v-for="group in groupedEntries"
          :key="group.group"
          class="trader-group"
        >
          <button
            type="button"
            class="group-header"
            :aria-expanded="!closedGroups.has(group.group)"
            @click="toggleGroup(group.group)"
          >
            <span class="group-title">
              <i class="trader-dot" :style="{ backgroundColor: group.color }" />
              <span class="group-name">{{ group.group }}</span>
              <span class="group-count mono-text">{{ group.items.length }}</span>
            </span>
            <span class="group-right">
              <span v-if="group.selectedCount" class="group-selected-badge mono-text">
                已选 {{ group.selectedCount }}
              </span>
              <svg
                width="12"
                height="12"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
                class="group-chevron"
                :class="{ 'is-closed': closedGroups.has(group.group) }"
                aria-hidden="true"
              >
                <path d="M6 9l6 6 6-6" />
              </svg>
            </span>
          </button>

          <div v-if="!closedGroups.has(group.group)" class="group-items">
            <div
              v-for="entry in group.items"
              :key="entry.id"
              class="task-card"
              :class="{
                'is-selected': selected.has(entry.id),
                'is-completed': isEntryCompleted(entry.id),
              }"
            >
              <div class="task-row">
                <button
                  type="button"
                  class="task-main"
                  :aria-pressed="selected.has(entry.id)"
                  @click="toggleEntry(entry)"
                >
                  <span class="checkbox-box" :class="{ 'is-checked': selected.has(entry.id) }" aria-hidden="true">
                    <svg v-if="selected.has(entry.id)" width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round">
                      <path d="M20 6L9 17l-5-5" />
                    </svg>
                  </span>
                  <span class="task-name">{{ entry.name }}</span>
                  <span v-if="isEntryCompleted(entry.id)" class="done-tag">完成</span>
                  <span v-else-if="!entry.locations.length" class="nopin-tag">无点位</span>
                </button>
                <button
                  type="button"
                  class="done-toggle-btn"
                  :class="{ 'is-done': isEntryCompleted(entry.id) }"
                  :title="isEntryCompleted(entry.id) ? '取消已完成标记' : '标记为已完成'"
                  @click.stop="emit('toggleCompleted', entry.id, !isEntryCompleted(entry.id))"
                >
                  ✓
                </button>
                <button
                  type="button"
                  class="details-btn"
                  :aria-label="`${entry.name}详情`"
                  @click.stop="emit('details', entry)"
                >
                  详情
                </button>
              </div>

              <div v-if="selected.has(entry.id) && (entry.objectives?.length || entry.locations.length)" class="task-detail">
                <ul v-if="entry.objectives?.length" class="instructions">
                  <li v-for="(objective, index) in entry.objectives" :key="index">{{ objective }}</li>
                </ul>
                <button
                  v-for="(location, index) in entry.locations"
                  :key="location.id"
                  type="button"
                  class="location-item"
                  :class="{ 'is-hidden': !isLocationVisible(entry.id, location.id) }"
                  :aria-pressed="isLocationVisible(entry.id, location.id)"
                  :title="isLocationVisible(entry.id, location.id) ? '点击隐藏该子点位图标' : '点击显示该子点位图标'"
                  @click="toggleLocation(entry, location)"
                >
                  <span
                    class="loc-index mono-text"
                    :style="
                      isLocationVisible(entry.id, location.id)
                        ? { color: group.color, backgroundColor: `${group.color}22` }
                        : undefined
                    "
                  >
                    {{ index + 1 }}
                  </span>
                  <span class="loc-title">{{ location.title }}</span>
                  <span class="floor-badge mono-text">
                    {{ floorBadge(location.floor) }}{{ location.area ? '·区' : '' }}
                  </span>
                  <span class="loc-eye" aria-hidden="true">
                    <svg v-if="isLocationVisible(entry.id, location.id)" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                      <path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z" />
                      <circle cx="12" cy="12" r="3" />
                    </svg>
                    <svg v-else width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                      <path d="M17.94 17.94A10.07 10.07 0 0 1 12 20c-7 0-11-8-11-8a18.45 18.45 0 0 1 5.06-5.94" />
                      <path d="M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 8 11 8a18.5 18.5 0 0 1-2.16 3.19" />
                      <line x1="1" y1="1" x2="23" y2="23" />
                    </svg>
                  </span>
                </button>
              </div>
            </div>
          </div>
        </div>
      </div>

      <footer v-if="selected.size" class="panel-footer">
        <span class="footer-stats mono-text">
          已选 <b>{{ selected.size }}</b> 项 · {{ selectedPinCount }} 标点
        </span>
        <button type="button" class="clear-btn" @click="clearSelection">清空</button>
      </footer>
    </aside>
  </Transition>
</template>

<style scoped>
.floating-pill {
  position: absolute;
  top: 14px;
  left: 14px;
  z-index: 20;
  height: 34px;
  padding: 0 13px;
  display: inline-flex;
  align-items: center;
  gap: 7px;
  border-radius: 999px;
  background: rgba(24, 27, 34, 0.92);
  border: 1px solid rgba(212, 163, 89, 0.48);
  color: var(--tarkov-text-primary, #f3f4f6);
  font-size: 12px;
  font-weight: 500;
  box-shadow: 0 6px 20px rgba(0, 0, 0, 0.42);
  backdrop-filter: blur(10px);
  cursor: pointer;
  transition: border-color 0.15s ease, background-color 0.15s ease, transform 0.15s ease;
}

.floating-pill:hover {
  border-color: var(--tarkov-gold, #d4a359);
  background: rgba(34, 38, 48, 0.96);
}

.floating-pill:active {
  transform: scale(0.97);
}

.pill-icon {
  color: var(--tarkov-gold, #d4a359);
  flex-shrink: 0;
}

.pill-text {
  white-space: nowrap;
}

.count-badge {
  padding: 0 7px;
  height: 18px;
  line-height: 18px;
  border-radius: 999px;
  background: var(--tarkov-gold-soft, rgba(212, 163, 89, 0.16));
  color: var(--tarkov-gold, #d4a359);
  font-size: 11px;
  font-weight: 600;
}

.count-badge.is-active {
  background: rgba(212, 163, 89, 0.24);
  color: #fde68a;
}

.objectives-panel {
  position: absolute;
  top: 12px;
  left: 12px;
  bottom: 12px;
  z-index: 25;
  width: clamp(296px, 25vw, 326px);
  display: flex;
  flex-direction: column;
  border-radius: 12px;
  background: rgba(24, 27, 34, 0.95);
  border: 1px solid var(--tarkov-border, #2a2f3a);
  backdrop-filter: blur(12px);
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.48);
  overflow: hidden;
}

.panel-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 10px 10px;
  border-bottom: 1px solid var(--tarkov-border, #2a2f3a);
  flex-shrink: 0;
}

.header-title {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 13px;
  color: var(--tarkov-text-primary, #f3f4f6);
  white-space: nowrap;
  flex-shrink: 0;
}

.title-accent {
  width: 3px;
  height: 14px;
  border-radius: 2px;
  background: var(--tarkov-gold, #d4a359);
  flex-shrink: 0;
}

.header-actions {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  flex-shrink: 0;
  white-space: nowrap;
}

.mini-action-btn {
  height: 26px;
  padding: 0 8px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  white-space: nowrap;
  flex-shrink: 0;
  border-radius: var(--tarkov-radius, 6px);
  border: 1px solid var(--tarkov-border, #2a2f3a);
  background: var(--tarkov-bg-control, #11141a);
  color: var(--tarkov-text-muted, #9ca3af);
  font-size: 11px;
  cursor: pointer;
  transition: all 0.15s ease;
}

.mini-action-btn:hover {
  color: var(--tarkov-text-primary, #f3f4f6);
  border-color: var(--tarkov-border-hover, rgba(212, 163, 89, 0.55));
}

.mini-action-btn.is-on {
  color: var(--tarkov-gold, #d4a359);
  background: var(--tarkov-gold-soft, rgba(212, 163, 89, 0.14));
  border-color: rgba(212, 163, 89, 0.5);
}

.toggle {
  width: 26px;
  height: 26px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  background: var(--tarkov-bg-control, #11141a);
  border: 1px solid var(--tarkov-border, #2a2f3a);
  border-radius: var(--tarkov-radius, 6px);
  color: var(--tarkov-text-muted, #9ca3af);
  cursor: pointer;
  transition: all 0.15s ease;
}

.toggle:hover {
  border-color: var(--tarkov-border-hover, rgba(212, 163, 89, 0.55));
  color: var(--tarkov-text-primary, #f3f4f6);
  background: rgba(255, 255, 255, 0.06);
}

.panel-tools {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 10px 10px 8px;
  border-bottom: 1px solid rgba(42, 47, 58, 0.7);
  flex-shrink: 0;
}

.filter-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}

.kind-tabs {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

.kind-btn {
  height: 26px;
  padding: 0 9px;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  border-radius: 6px;
  border: 1px solid var(--tarkov-border, #2a2f3a);
  background: var(--tarkov-bg-control, #11141a);
  color: var(--tarkov-text-muted, #9ca3af);
  font-size: 12px;
  cursor: pointer;
  transition: all 0.15s ease;
}

.kind-btn:hover {
  color: var(--tarkov-text-primary, #f3f4f6);
}

.kind-btn.is-active {
  color: var(--tarkov-gold, #d4a359);
  background: var(--tarkov-gold-soft, rgba(212, 163, 89, 0.14));
  border-color: rgba(212, 163, 89, 0.45);
  font-weight: 600;
}

.kind-btn.is-active.is-event {
  color: #fb7185;
  background: rgba(251, 113, 133, 0.14);
  border-color: rgba(251, 113, 133, 0.45);
}

.kind-btn {
  padding: 0 7px;
  font-size: 11px;
}

.tab-count {
  font-size: 11px;
  opacity: 0.85;
}

.only-selected-btn {
  height: 26px;
  padding: 0 9px;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  border-radius: 6px;
  border: 1px solid var(--tarkov-border, #2a2f3a);
  background: var(--tarkov-bg-control, #11141a);
  color: var(--tarkov-text-muted, #9ca3af);
  font-size: 12px;
  cursor: pointer;
  transition: all 0.15s ease;
  white-space: nowrap;
}

.only-selected-btn:hover {
  color: var(--tarkov-text-primary, #f3f4f6);
}

.status-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: #6b7280;
}

.only-selected-btn.is-on {
  color: #4ade80;
  background: rgba(34, 197, 94, 0.14);
  border-color: rgba(34, 197, 94, 0.45);
  font-weight: 500;
}

.only-selected-btn.is-on .status-dot {
  background: #22c55e;
  box-shadow: 0 0 6px #22c55e;
}

.progress-mode-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}

.progress-modes {
  display: inline-flex;
  align-items: center;
  padding: 2px;
  gap: 2px;
  border-radius: 6px;
  background: var(--tarkov-bg-control, #11141a);
  border: 1px solid var(--tarkov-border, #2a2f3a);
}

.pm-btn {
  height: 20px;
  padding: 0 7px;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: var(--tarkov-text-muted, #9ca3af);
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
  transition: all 0.15s ease;
}

.pm-btn:hover {
  color: var(--tarkov-text-primary, #f3f4f6);
}

.pm-btn.is-active {
  color: var(--tarkov-gold, #d4a359);
  background: var(--tarkov-gold-soft, rgba(212, 163, 89, 0.2));
}

.hide-done-btn {
  height: 26px;
  font-size: 11px;
}

.hide-done-btn.is-done-on {
  color: #4ade80;
  background: rgba(34, 197, 94, 0.12);
  border-color: rgba(34, 197, 94, 0.4);
}

.hide-done-btn.is-done-on .status-dot {
  background: #22c55e;
}

.inferred-banner {
  margin: 8px 10px 0;
  padding: 7px 8px;
  border-radius: 7px;
  border: 1px solid rgba(212, 163, 89, 0.4);
  background: rgba(212, 163, 89, 0.1);
  flex-shrink: 0;
}

.inferred-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  font-size: 11px;
}

.inferred-text {
  color: #fde68a;
  white-space: nowrap;
}

.inferred-actions,
.inferred-row-actions {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

.inf-btn {
  padding: 2px 6px;
  border-radius: 4px;
  border: 1px solid rgba(156, 163, 175, 0.35);
  background: rgba(17, 20, 26, 0.8);
  color: #d1d5db;
  font-size: 11px;
  cursor: pointer;
}

.inf-btn:hover {
  border-color: var(--tarkov-gold, #d4a359);
  color: #ffffff;
}

.inf-btn.is-primary {
  border-color: rgba(34, 197, 94, 0.45);
  background: rgba(34, 197, 94, 0.16);
  color: #4ade80;
}

.inferred-list {
  margin-top: 6px;
  padding-top: 6px;
  border-top: 1px solid rgba(212, 163, 89, 0.25);
  max-height: 150px;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.inferred-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  font-size: 11px;
}

.inferred-info {
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.inferred-name {
  color: #f3f4f6;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.inferred-from {
  color: #9ca3af;
  font-size: 10px;
}

.task-card.is-completed {
  opacity: 0.58;
}

.task-card.is-completed .task-name {
  text-decoration: line-through;
}

.done-tag {
  padding: 0 5px;
  border-radius: 4px;
  background: rgba(34, 197, 94, 0.16);
  color: #4ade80;
  font-size: 10px;
  flex-shrink: 0;
}

.done-toggle-btn {
  flex-shrink: 0;
  width: 20px;
  height: 20px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: #6b7280;
  font-size: 11px;
  cursor: pointer;
}

.done-toggle-btn:hover {
  background: rgba(34, 197, 94, 0.16);
  color: #4ade80;
}

.done-toggle-btn.is-done {
  color: #4ade80;
}

.panel-list {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
  padding: 8px 10px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.panel-list::-webkit-scrollbar {
  width: 5px;
}

.panel-list::-webkit-scrollbar-track {
  background: transparent;
}

.panel-list::-webkit-scrollbar-thumb {
  background: rgba(156, 163, 175, 0.25);
  border-radius: 999px;
}

.panel-list::-webkit-scrollbar-thumb:hover {
  background: rgba(212, 163, 89, 0.45);
}

.status {
  margin: 24px 8px;
  text-align: center;
  font-size: 12px;
  line-height: 1.5;
  color: var(--tarkov-text-muted, #9ca3af);
}

.trader-group {
  border-radius: 8px;
  border: 1px solid var(--tarkov-border, #2a2f3a);
  background: rgba(17, 20, 26, 0.85);
  overflow: hidden;
  flex-shrink: 0;
}

.group-header {
  width: 100%;
  padding: 8px 10px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  border: none;
  background: transparent;
  color: var(--tarkov-text-primary, #f3f4f6);
  font-size: 12px;
  cursor: pointer;
  transition: background-color 0.15s ease;
}

.group-header:hover {
  background: rgba(255, 255, 255, 0.04);
}

.group-title {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  font-weight: 600;
  min-width: 0;
}

.trader-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  flex-shrink: 0;
}

.group-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.group-count {
  color: var(--tarkov-text-muted, #9ca3af);
  font-weight: 400;
  font-size: 11px;
}

.group-right {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  flex-shrink: 0;
}

.group-selected-badge {
  padding: 0 6px;
  height: 18px;
  line-height: 18px;
  border-radius: 999px;
  background: rgba(212, 163, 89, 0.2);
  color: var(--tarkov-gold, #d4a359);
  font-size: 10px;
  font-weight: 600;
}

.group-chevron {
  color: var(--tarkov-text-muted, #9ca3af);
  transition: transform 0.15s ease;
}

.group-chevron.is-closed {
  transform: rotate(-90deg);
}

.group-items {
  padding: 0 7px 7px;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.task-card {
  border-radius: 6px;
  border: 1px solid transparent;
  background: rgba(28, 32, 41, 0.85);
  transition: border-color 0.15s ease, background-color 0.15s ease;
}

.task-card:hover {
  border-color: rgba(156, 163, 175, 0.25);
}

.task-card.is-selected {
  border-color: rgba(212, 163, 89, 0.48);
  background: rgba(45, 39, 29, 0.9);
}

.task-row {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 2px;
}

.task-main {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 5px 6px;
  border: none;
  background: transparent;
  color: var(--tarkov-text-primary, #f3f4f6);
  font-size: 12px;
  text-align: left;
  cursor: pointer;
}

.checkbox-box {
  width: 14px;
  height: 14px;
  flex-shrink: 0;
  border-radius: 3px;
  border: 1px solid #4b5563;
  background: #11141a;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  color: #0f1115;
  transition: all 0.15s ease;
}

.checkbox-box.is-checked {
  background: var(--tarkov-gold, #d4a359);
  border-color: var(--tarkov-gold, #d4a359);
}

.task-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.nopin-tag {
  font-size: 10px;
  color: #6b7280;
  flex-shrink: 0;
}

.details-btn {
  flex-shrink: 0;
  padding: 3px 6px;
  margin-right: 2px;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: var(--tarkov-text-muted, #9ca3af);
  font-size: 11px;
  cursor: pointer;
  transition: all 0.15s ease;
}

.details-btn:hover {
  color: var(--tarkov-gold, #d4a359);
  background: rgba(255, 255, 255, 0.06);
}

.task-detail {
  padding: 0 7px 7px;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.instructions {
  margin: 0 0 2px;
  padding-left: 20px;
  font-size: 11px;
  line-height: 1.45;
  color: #c4c8ce;
}

.location-item {
  width: 100%;
  display: flex;
  align-items: flex-start;
  gap: 6px;
  padding: 5px 7px;
  border: 1px solid transparent;
  border-radius: 5px;
  background: rgba(17, 20, 26, 0.85);
  color: #cbd5e1;
  font-size: 11px;
  text-align: left;
  cursor: pointer;
  transition: all 0.15s ease;
}

.location-item:hover {
  background: rgba(17, 20, 26, 1);
  color: var(--tarkov-text-primary, #f3f4f6);
}

.location-item.is-hidden {
  opacity: 0.45;
  color: var(--tarkov-text-muted, #9ca3af);
}

.location-item.is-hidden .loc-title {
  text-decoration: line-through;
}

.location-item.is-hidden .loc-index {
  background: rgba(107, 114, 128, 0.25);
  color: #9ca3af;
}

.loc-eye {
  flex-shrink: 0;
  display: inline-flex;
  align-items: center;
  margin-top: 2px;
  color: var(--tarkov-text-muted, #9ca3af);
}

.location-item:not(.is-hidden) .loc-eye {
  color: var(--tarkov-gold, #d4a359);
}

.loc-index {
  width: 16px;
  height: 16px;
  flex-shrink: 0;
  border-radius: 50%;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 10px;
  font-weight: 700;
  margin-top: 1px;
}

.loc-title {
  flex: 1;
  min-width: 0;
  line-height: 1.38;
  word-break: break-word;
}

.floor-badge {
  flex-shrink: 0;
  padding: 1px 5px;
  border-radius: 4px;
  background: #222630;
  color: var(--tarkov-text-muted, #9ca3af);
  font-size: 10px;
}

.panel-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 8px 12px;
  border-top: 1px solid var(--tarkov-border, #2a2f3a);
  background: rgba(17, 20, 26, 0.92);
  font-size: 12px;
  flex-shrink: 0;
}

.footer-stats {
  color: var(--tarkov-text-muted, #9ca3af);
}

.footer-stats b {
  color: var(--tarkov-gold, #d4a359);
}

.clear-btn {
  padding: 3px 8px;
  border-radius: 5px;
  border: 1px solid var(--tarkov-border, #2a2f3a);
  background: transparent;
  color: var(--tarkov-text-muted, #9ca3af);
  font-size: 11px;
  cursor: pointer;
  transition: all 0.15s ease;
}

.clear-btn:hover {
  color: var(--tarkov-text-primary, #f3f4f6);
  border-color: rgba(156, 163, 175, 0.45);
}

.drawer-slide-enter-active,
.drawer-slide-leave-active {
  transition: transform 0.22s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.18s ease;
}

.drawer-slide-enter-from,
.drawer-slide-leave-to {
  transform: translateX(-16px);
  opacity: 0;
}

.pill-fade-enter-active,
.pill-fade-leave-active {
  transition: opacity 0.16s ease, transform 0.16s ease;
}

.pill-fade-enter-from,
.pill-fade-leave-to {
  opacity: 0;
  transform: scale(0.92);
}
</style>
