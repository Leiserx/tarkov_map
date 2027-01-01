<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue';

const props = defineProps<{
  autoCenter: boolean;
  showLabels: boolean;
  showPoints: boolean;
  showPmcExtracts: boolean;
  showScavExtracts: boolean;
  showTransits: boolean;
}>();

const emit = defineEmits<{
  'update:autoCenter': [val: boolean];
  'update:showLabels': [val: boolean];
  'update:showPoints': [val: boolean];
  'update:showPmcExtracts': [val: boolean];
  'update:showScavExtracts': [val: boolean];
  'update:showTransits': [val: boolean];
}>();

const dockRef = ref<HTMLElement | null>(null);
const menuOpen = ref(false);

function togglePmc() {
  if (!props.showPoints) {
    emit('update:showPoints', true);
    emit('update:showPmcExtracts', true);
    return;
  }
  emit('update:showPmcExtracts', !props.showPmcExtracts);
}

function toggleScav() {
  if (!props.showPoints) {
    emit('update:showPoints', true);
    emit('update:showScavExtracts', true);
    return;
  }
  emit('update:showScavExtracts', !props.showScavExtracts);
}

function toggleTransits() {
  if (!props.showPoints) {
    emit('update:showPoints', true);
    emit('update:showTransits', true);
    return;
  }
  emit('update:showTransits', !props.showTransits);
}

function handleDocumentPointerDown(event: PointerEvent) {
  if (!menuOpen.value) return;
  const target = event.target as Node | null;
  if (dockRef.value && target && !dockRef.value.contains(target)) {
    menuOpen.value = false;
  }
}

function handleDocumentKeyDown(event: KeyboardEvent) {
  if (event.key === 'Escape' && menuOpen.value) {
    menuOpen.value = false;
  }
}

onMounted(() => {
  document.addEventListener('pointerdown', handleDocumentPointerDown);
  document.addEventListener('keydown', handleDocumentKeyDown);
});

onUnmounted(() => {
  document.removeEventListener('pointerdown', handleDocumentPointerDown);
  document.removeEventListener('keydown', handleDocumentKeyDown);
});
</script>

<template>
  <div ref="dockRef" class="display-dock" @pointerdown.stop @wheel.stop>
    <Transition name="display-pop">
      <div v-if="menuOpen" class="display-popover" role="dialog" aria-label="显示选项">
        <div class="display-popover-header">
          <span>显示选项</span>
        </div>

        <div class="display-popover-item">
          <span class="display-popover-label" :class="{ 'is-on': showPoints }">撤离 / 转移</span>
          <el-switch
            :model-value="showPoints"
            size="small"
            @update:model-value="emit('update:showPoints', Boolean($event))"
          />
        </div>

        <div class="display-popover-item">
          <span class="display-popover-label" :class="{ 'is-on': showLabels }">地区名</span>
          <el-switch
            :model-value="showLabels"
            size="small"
            @update:model-value="emit('update:showLabels', Boolean($event))"
          />
        </div>

        <div class="display-popover-item">
          <span class="display-popover-label" :class="{ 'is-on': autoCenter }">居中跟随</span>
          <el-switch
            :model-value="autoCenter"
            size="small"
            @update:model-value="emit('update:autoCenter', Boolean($event))"
          />
        </div>
      </div>
    </Transition>

    <div class="display-dock-bar">
      <button
        type="button"
        class="legend-item legend-toggle"
        :class="{ 'is-active is-pmc': showPoints && showPmcExtracts, 'is-off': !showPoints || !showPmcExtracts }"
        :aria-pressed="showPoints && showPmcExtracts"
        title="点击切换显示 PMC 撤离点"
        @click="togglePmc"
      >
        <i class="dot dot-pmc" />
        <span class="legend-text">PMC</span>
      </button>
      <button
        type="button"
        class="legend-item legend-toggle"
        :class="{ 'is-active is-scav': showPoints && showScavExtracts, 'is-off': !showPoints || !showScavExtracts }"
        :aria-pressed="showPoints && showScavExtracts"
        title="点击切换显示 Scav 撤离点"
        @click="toggleScav"
      >
        <i class="dot dot-scav" />
        <span class="legend-text">SCAV</span>
      </button>
      <span
        class="legend-item legend-static"
        :class="{ 'is-off': !showPoints || (!showPmcExtracts && !showScavExtracts) }"
        title="通用撤离点在开启 PMC 或 SCAV 时自动显示"
      >
        <i class="dot dot-shared" />
        <span class="legend-text legend-text-secondary">通用</span>
      </span>
      <button
        type="button"
        class="legend-item legend-toggle"
        :class="{ 'is-active is-transit': showPoints && showTransits, 'is-off': !showPoints || !showTransits }"
        :aria-pressed="showPoints && showTransits"
        title="点击切换显示转移点"
        @click="toggleTransits"
      >
        <i class="diamond" />
        <span class="legend-text">转移</span>
      </button>

      <span class="dock-divider" aria-hidden="true" />

      <button
        type="button"
        class="dock-more-btn"
        :class="{ 'is-open': menuOpen }"
        :aria-expanded="menuOpen"
        aria-label="更多显示选项"
        title="更多显示选项"
        @click="menuOpen = !menuOpen"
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
      </button>
    </div>
  </div>
</template>

<style scoped>
.display-dock {
  position: absolute;
  right: 16px;
  bottom: 16px;
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 8px;
  z-index: 15;
  pointer-events: auto;
  max-width: calc(100% - 32px);
}

.display-popover {
  width: 204px;
  padding: 10px 10px 8px;
  border-radius: 10px;
  background: rgba(24, 27, 34, 0.96);
  border: 1px solid var(--tarkov-border);
  box-shadow: 0 12px 28px rgba(0, 0, 0, 0.45);
  backdrop-filter: blur(12px);
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.display-popover-header {
  padding: 0 4px 6px;
  margin-bottom: 2px;
  border-bottom: 1px solid var(--tarkov-border);
  font-size: 12px;
  color: var(--tarkov-text-muted);
}

.display-popover-item {
  height: 30px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 6px;
  border-radius: var(--tarkov-radius);
  transition: background-color 0.15s ease;
}

.display-popover-item:hover {
  background: rgba(255, 255, 255, 0.04);
}

.display-popover-label {
  font-size: 12px;
  color: var(--tarkov-text-muted);
}

.display-popover-label.is-on {
  color: var(--tarkov-text-primary);
}

.display-pop-enter-active,
.display-pop-leave-active {
  transition: opacity 0.15s ease, transform 0.16s cubic-bezier(0.22, 1, 0.36, 1);
}

.display-pop-enter-from,
.display-pop-leave-to {
  opacity: 0;
  transform: translateY(6px) scale(0.97);
}

.display-dock-bar {
  height: 34px;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 0 5px 0 6px;
  border-radius: 999px;
  background: rgba(24, 27, 34, 0.9);
  border: 1px solid var(--tarkov-border);
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.38);
  backdrop-filter: blur(10px);
  font-size: 12px;
  color: var(--tarkov-text-muted);
}

.legend-item {
  height: 24px;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 0 8px;
  border-radius: 999px;
  white-space: nowrap;
  transition: opacity 0.15s ease, color 0.15s ease, background-color 0.15s ease;
}

.legend-static {
  padding: 0 6px;
  color: var(--tarkov-text-primary);
}

.legend-toggle {
  appearance: none;
  background: transparent;
  border: none;
  font: inherit;
  font-weight: 500;
  color: var(--tarkov-text-primary);
  cursor: pointer;
}

.legend-toggle:hover {
  background: rgba(255, 255, 255, 0.08);
}

.legend-toggle.is-active.is-pmc {
  background: rgba(34, 197, 94, 0.14);
  color: #4ade80;
}

.legend-toggle.is-active.is-scav {
  background: rgba(245, 158, 11, 0.14);
  color: #fbbf24;
}

.legend-toggle.is-active.is-transit {
  background: rgba(192, 132, 252, 0.14);
  color: #d8b4fe;
}

.legend-item.is-off {
  opacity: 0.4;
  color: var(--tarkov-text-muted);
}

.legend-toggle.is-off {
  text-decoration: line-through;
}

.dock-divider {
  width: 1px;
  height: 14px;
  margin: 0 2px;
  background: var(--tarkov-border);
  flex-shrink: 0;
}

.dock-more-btn {
  width: 24px;
  height: 24px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: none;
  border-radius: 999px;
  background: transparent;
  color: var(--tarkov-text-muted);
  cursor: pointer;
  transition: color 0.15s ease, background-color 0.15s ease;
}

.dock-more-btn:hover {
  color: var(--tarkov-text-primary);
  background: rgba(255, 255, 255, 0.08);
}

.dock-more-btn.is-open {
  color: var(--tarkov-gold);
  background: var(--tarkov-gold-soft);
}

.dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  display: inline-block;
  flex-shrink: 0;
}

.dot-pmc {
  background-color: #22c55e;
}

.dot-scav {
  background-color: #f59e0b;
}

.dot-shared {
  background-color: #38bdf8;
}

.diamond {
  width: 7px;
  height: 7px;
  background-color: #c084fc;
  transform: rotate(45deg);
  display: inline-block;
  flex-shrink: 0;
}

/* 窄窗口时折叠次要文字或紧凑间距，避免与左下楼层栏碰撞 */
@media (max-width: 980px) {
  .legend-text-secondary {
    display: none;
  }
  .legend-item {
    padding: 0 6px;
  }
}

@media (max-width: 720px) {
  .display-dock {
    right: 10px;
    bottom: 10px;
  }
  .display-dock-bar {
    height: 32px;
    gap: 2px;
  }
  .legend-text {
    display: none;
  }
  .legend-item {
    padding: 0 6px;
  }
}
</style>
