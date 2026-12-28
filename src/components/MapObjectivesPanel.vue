<script setup lang="ts">
import { computed, ref } from 'vue';
import type { MapObjectiveEntry, MapObjectiveLocation } from '@/types';

const props = defineProps<{ entries: MapObjectiveEntry[] }>();
const collapsed = defineModel<boolean>('collapsed', { required: true });
const emit = defineEmits<{
  select: [locations: MapObjectiveLocation[] | null, focus: MapObjectiveLocation[] | null];
  details: [entry: MapObjectiveEntry];
}>();

const query = ref('');
const showingAll = ref(false);
const activeTab = ref<MapObjectiveEntry['kind']>('task');
const selected = ref(new Map<string, MapObjectiveLocation[]>());
const tabs = [
  { kind: 'task', label: '任务' },
  { kind: 'story', label: '剧情' },
] as const;
const visibleEntries = computed(() => {
  const keyword = query.value.trim().toLowerCase();
  return props.entries.filter((entry) =>
    entry.kind === activeTab.value &&
    [entry.name, entry.search, ...(entry.objectives ?? []), ...entry.locations.map((location) => location.title)]
      .some((text) => text?.toLowerCase().includes(keyword))
  );
});

function toggleAll() {
  showingAll.value = !showingAll.value;
  selected.value.clear();
  emit('select', showingAll.value ? null : [], null);
}

function updateSelection(focus: MapObjectiveLocation[] | null) {
  showingAll.value = false;
  emit('select', [...selected.value.values()].flat(), focus);
}

function toggleEntry(entry: MapObjectiveEntry) {
  if (selected.value.delete(entry.id)) {
    updateSelection(null);
    return;
  }
  selected.value.set(entry.id, entry.locations);
  updateSelection(entry.locations);
}

function toggleLocation(entry: MapObjectiveEntry, location: MapObjectiveLocation) {
  const current = selected.value.get(entry.id);
  const isIsolated = entry.locations.length > 1 && current?.length === 1 && current[0].id === location.id;
  selected.value.set(entry.id, isIsolated ? entry.locations : [location]);
  updateSelection(isIsolated ? null : [location]);
}
</script>

<template>
  <Transition name="pill-fade">
    <button
      v-if="collapsed"
      class="floating-pill"
      type="button"
      :aria-expanded="false"
      aria-label="展开任务侧栏"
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
      <span v-if="entries.length" class="count-badge mono-text">{{ entries.length }}</span>
    </button>
  </Transition>

  <Transition name="drawer-slide">
    <aside v-if="!collapsed" class="objectives-panel" aria-label="任务和剧情" @wheel.stop>
      <header class="panel-header">
        <div class="header-title">
          <span class="title-accent" aria-hidden="true" />
          <strong>任务 / 剧情</strong>
          <span v-if="entries.length" class="count-badge mono-text">{{ entries.length }}</span>
        </div>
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
      </header>
      <div class="panel-tools">
        <el-input v-model="query" clearable size="small" placeholder="搜索任务或剧情" aria-label="搜索任务或剧情" />
        <button type="button" class="entry" :aria-pressed="showingAll" @click="toggleAll">
          {{ showingAll ? '隐藏全部' : '显示全部' }}
        </button>
      </div>
      <el-tabs v-model="activeTab" class="objective-tabs" stretch>
        <el-tab-pane v-for="tab in tabs" :key="tab.kind" :name="tab.kind" :label="tab.label">
          <div v-if="activeTab === tab.kind" class="panel-list">
            <p v-if="!visibleEntries.length" class="status">
              {{ query.trim() ? `没有匹配的${tab.label}。` : `此地图暂无${tab.label}数据。` }}
            </p>
            <div v-for="entry in visibleEntries" :key="entry.id">
              <div class="entry-row">
                <button type="button" class="entry" :aria-pressed="selected.has(entry.id)" @click="toggleEntry(entry)">
                  <span>{{ entry.name }}</span>
                  <small>{{ entry.locations.length ? `${entry.locations.length} 处` : '无固定点位' }}</small>
                </button>
                <button type="button" class="details" :aria-label="`${entry.name}详情`" @click="emit('details', entry)">详情</button>
              </div>
              <div v-if="selected.has(entry.id)" class="entry-detail">
                <ul v-if="entry.objectives?.length" class="instructions">
                  <li v-for="(objective, index) in entry.objectives" :key="index">{{ objective }}</li>
                </ul>
                <button
                  v-for="(location, index) in entry.locations"
                  :key="location.id"
                  type="button"
                  class="entry location"
                  :aria-pressed="selected.get(entry.id)?.length === 1 && selected.get(entry.id)?.[0].id === location.id"
                  @click="toggleLocation(entry, location)"
                >
                  <span>{{ index + 1 }}. {{ location.title }}</span>
                  <small>{{ location.floor === '-1' ? '地下 1 层' : `${location.floor} 层` }}{{ location.area ? ' · 区域' : '' }}</small>
                </button>
              </div>
            </div>
          </div>
        </el-tab-pane>
      </el-tabs>
    </aside>
  </Transition>
</template>

<style scoped>
.floating-pill {
  position: absolute;
  top: 12px;
  left: 12px;
  z-index: 20;
  height: 32px;
  padding: 0 12px;
  display: inline-flex;
  align-items: center;
  gap: 7px;
  border-radius: 999px;
  background: rgba(24, 27, 34, 0.92);
  border: 1px solid rgba(212, 163, 89, 0.5);
  color: var(--tarkov-text-primary, #f3f4f6);
  font-size: 12px;
  font-weight: 500;
  box-shadow: 0 6px 18px rgba(0, 0, 0, 0.4);
  backdrop-filter: blur(8px);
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
  padding: 0 6px;
  height: 18px;
  line-height: 18px;
  border-radius: 999px;
  background: var(--tarkov-gold-soft, rgba(212, 163, 89, 0.16));
  color: var(--tarkov-gold, #d4a359);
  font-size: 11px;
  font-weight: 600;
}

.objectives-panel {
  position: absolute;
  top: 0;
  left: 0;
  bottom: 0;
  z-index: 25;
  width: clamp(228px, 24vw, 296px);
  display: flex;
  flex-direction: column;
  background: rgba(24, 27, 34, 0.96);
  border-right: 1px solid var(--tarkov-border, #2a2f3a);
  backdrop-filter: blur(10px);
  box-shadow: 8px 0 24px rgba(0, 0, 0, 0.38);
}

.panel-header,
.entry {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.panel-header {
  padding: 10px 10px 8px;
  border-bottom: 1px solid var(--tarkov-border, #2a2f3a);
  margin-bottom: 8px;
}

.header-title {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  font-size: 13px;
  color: var(--tarkov-text-primary, #f3f4f6);
}

.title-accent {
  width: 4px;
  height: 14px;
  border-radius: 2px;
  background: var(--tarkov-gold, #d4a359);
}

.panel-tools { display: grid; gap: 6px; padding: 0 8px 8px; }
.objective-tabs { flex: 1; min-height: 0; display: flex; flex-direction: column; }
.objective-tabs :deep(.el-tabs__header) { margin: 0 8px 8px; }
.objective-tabs :deep(.el-tabs__content) { flex: 1; min-height: 0; }
.objective-tabs :deep(.el-tab-pane) { height: 100%; }
.panel-list { height: 100%; overflow: auto; overscroll-behavior: contain; padding: 0 8px 8px; }
.status, .instructions { font-size: 12px; color: #c4c8ce; }
.instructions { padding-left: 18px; }

.toggle,
.details,
.entry {
  background: #222529;
  border: 1px solid transparent;
  border-radius: 4px;
  color: #e7e9ed;
  cursor: pointer;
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
  transition: border-color 0.15s ease, color 0.15s ease, background-color 0.15s ease;
}

.entry-row { display: flex; gap: 4px; align-items: stretch; }
.details { flex-shrink: 0; margin-bottom: 3px; padding: 0 6px; font-size: 12px; }
.entry { width: 100%; margin-bottom: 3px; padding: 6px; text-align: left; }
.entry small { color: #bac0c9; flex-shrink: 0; }
.entry:hover, .details:hover { background: #30343a; }
.toggle:hover {
  border-color: var(--tarkov-border-hover, rgba(212, 163, 89, 0.55));
  color: var(--tarkov-text-primary, #f3f4f6);
  background: rgba(255, 255, 255, 0.06);
}
.entry[aria-pressed="true"] { border-color: #b39b69; background: #353026; }
.entry-detail { margin: 4px 0 8px 7px; }
.location { font-size: 12px; }

.drawer-slide-enter-active,
.drawer-slide-leave-active {
  transition: transform 0.22s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.18s ease;
}

.drawer-slide-enter-from,
.drawer-slide-leave-to {
  transform: translateX(-100%);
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
