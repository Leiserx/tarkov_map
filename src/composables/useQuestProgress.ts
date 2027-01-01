import { computed, ref, type Ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { ElMessage } from 'element-plus';
import builtInTaskPrereqs from '@/data/task-prereqs.json';
import { readStorageBool, writeStorageBool } from '@/utils/storage';
import type {
  AppSettings,
  InferredQuestItem,
  MapObjectiveEntry,
  QuestProgressMode,
  QuestProgressStore,
  ScanQuestLogsResult,
  SeasonAndPrereqsPayload,
} from '@/types';

const PROGRESS_PROMPT_KEY = 'questProgress.promptDismissed';

export function formatScanSummary(result: ScanQuestLogsResult, label: string): string {
  const modeKey = (result.mode === 'pvp' || result.mode === 'pve' || result.mode === 'pvps'
    ? result.mode
    : result.store.activeMode) as QuestProgressMode;
  const mp = result.store.modes[modeKey];
  const base = `已同步 ${label} 进度：${mp?.autoCompleted.length ?? 0} 完成 / ${mp?.autoAccepted.length ?? 0} 接取`;
  const detail = result.skippedFiles > 0
    ? `（已读 ${result.scannedFiles} 个日志，跳过 ${result.skippedFiles} 个异常文件）`
    : `（已读 ${result.scannedFiles} 个日志）`;
  return `${base}${detail}`;
}

export function useQuestProgress(options: {
  isTauri: boolean;
  settings: Ref<AppSettings>;
  objectivesByMap: Ref<Record<string, MapObjectiveEntry[]>>;
  objectiveEntries: Ref<MapObjectiveEntry[]>;
  persistSettings: (next: AppSettings) => Promise<void>;
}) {
  const { isTauri, settings, objectivesByMap, objectiveEntries, persistSettings } = options;

  const questProgress = ref<QuestProgressStore | null>(null);
  const taskPrereqs = ref<Record<string, string[]>>(builtInTaskPrereqs as Record<string, string[]>);
  const syncingPrereqs = ref(false);
  const progressPromptVisible = ref(false);
  const progressPromptMode = ref<QuestProgressMode>('pvps');
  const progressSyncingPrompt = ref(false);

  const activeProgressMode = computed<QuestProgressMode>(
    () => questProgress.value?.activeMode ?? 'pvps'
  );
  const currentModeProgress = computed(() => questProgress.value?.modes?.[activeProgressMode.value]);

  const completedTaskIds = computed<Set<string>>(() => {
    const mp = currentModeProgress.value;
    if (!mp) return new Set();
    const set = new Set<string>([...mp.autoCompleted, ...mp.manualCompleted]);
    for (const id of mp.manualUncompleted) set.delete(id);
    return set;
  });

  const allTaskNames = computed<Map<string, string>>(() => {
    const map = new Map<string, string>();
    for (const list of Object.values(objectivesByMap.value)) {
      for (const entry of list) {
        if (!map.has(entry.id)) map.set(entry.id, entry.name);
      }
    }
    return map;
  });

  // 基于任务链反向推断当前地图上可能已完成的前置任务（仅 status === ["complete"]）
  const inferredCurrentMapItems = computed<InferredQuestItem[]>(() => {
    const mp = currentModeProgress.value;
    if (!mp) return [];
    const completed = completedTaskIds.value;
    const dismissed = new Set(mp.dismissedInferred);
    const manualUncomp = new Set(mp.manualUncompleted);
    const seeds = new Set([...completed, ...mp.autoAccepted]);
    const inferred = new Map<string, string>();
    const queue = [...seeds];

    while (queue.length) {
      const id = queue.pop()!;
      const reqs = taskPrereqs.value[id];
      if (!reqs) continue;
      const fromName = allTaskNames.value.get(id) ?? id;
      for (const pid of reqs) {
        if (completed.has(pid) || manualUncomp.has(pid) || inferred.has(pid)) continue;
        inferred.set(pid, fromName);
        queue.push(pid);
      }
    }

    const out: InferredQuestItem[] = [];
    for (const entry of objectiveEntries.value) {
      if (entry.kind !== 'task') continue;
      const fromName = inferred.get(entry.id);
      if (fromName && !dismissed.has(entry.id)) {
        out.push({ id: entry.id, name: entry.name, fromName });
      }
    }
    return out;
  });

  async function loadQuestProgress() {
    if (!isTauri) return;
    questProgress.value = await invoke<QuestProgressStore>('get_quest_progress');
    progressPromptMode.value = questProgress.value.activeMode ?? 'pvps';
  }

  function applyQuestProgressUpdate(payload: QuestProgressStore) {
    questProgress.value = payload;
  }

  async function handleProgressModeChange(mode: QuestProgressMode) {
    if (!isTauri) return;
    try {
      questProgress.value = await invoke<QuestProgressStore>('set_quest_progress_mode', { mode });
    } catch (err) {
      ElMessage.error(`切换进度模式失败：${String(err)}`);
    }
  }

  async function handleToggleQuestCompleted(taskId: string, completed: boolean) {
    if (!isTauri) return;
    try {
      questProgress.value = await invoke<QuestProgressStore>('toggle_manual_quest_completed', {
        mode: activeProgressMode.value,
        taskId,
        completed,
      });
    } catch (err) {
      ElMessage.error(`更新任务状态失败：${String(err)}`);
    }
  }

  async function handleConfirmInferred(taskIds: string[]) {
    if (!isTauri || !taskIds.length) return;
    try {
      questProgress.value = await invoke<QuestProgressStore>('confirm_inferred_quests', {
        mode: activeProgressMode.value,
        taskIds,
      });
      ElMessage.success(`已将 ${taskIds.length} 个前置任务标记为已完成`);
    } catch (err) {
      ElMessage.error(`确认前置任务失败：${String(err)}`);
    }
  }

  async function handleDismissInferred(taskIds: string[]) {
    if (!isTauri || !taskIds.length) return;
    try {
      questProgress.value = await invoke<QuestProgressStore>('dismiss_inferred_quests', {
        mode: activeProgressMode.value,
        taskIds,
      });
    } catch (err) {
      ElMessage.error(`忽略推荐失败：${String(err)}`);
    }
  }

  async function handleScanQuestLogs(logsDir: string) {
    if (!isTauri) return;
    const mode = activeProgressMode.value;
    try {
      const result = await invoke<ScanQuestLogsResult>('scan_quest_logs', { logsDir, mode });
      questProgress.value = result.store;
      const msg = formatScanSummary(result, mode.toUpperCase());
      if (result.skippedFiles > 0) {
        ElMessage.warning(msg);
      } else {
        ElMessage.success(msg);
      }
    } catch (err) {
      ElMessage.error(`扫描历史日志失败：${String(err)}`);
    }
  }

  async function handleSyncSeasonPrereqs(payload: { proxyUrl: string }) {
    if (!isTauri) return;
    syncingPrereqs.value = true;
    try {
      const trimmedProxy = payload.proxyUrl.trim();
      const res = await invoke<SeasonAndPrereqsPayload>('sync_season_and_prereqs', {
        proxyUrl: trimmedProxy || null,
      });
      taskPrereqs.value = res.prereqs;
      questProgress.value = res.store;
      if (trimmedProxy !== settings.value.mapDataProxy) {
        await persistSettings({ ...settings.value, mapDataProxy: trimmedProxy });
      }
      ElMessage.success(`已同步赛季信息与 ${Object.keys(res.prereqs).length} 条任务前置依赖`);
    } catch (err) {
      ElMessage.error(`同步任务链失败：${String(err)}`);
    } finally {
      syncingPrereqs.value = false;
    }
  }

  async function handleResetQuestProgress(mode: QuestProgressMode) {
    if (!isTauri) return;
    try {
      questProgress.value = await invoke<QuestProgressStore>('reset_quest_progress', { mode });
      ElMessage.success(`已清空 ${mode.toUpperCase()} 任务进度`);
    } catch (err) {
      ElMessage.error(`清空进度失败：${String(err)}`);
    }
  }

  function maybePromptProgressSync() {
    if (!isTauri) return;
    if (!settings.value.logsDir?.trim()) return;
    const current = questProgress.value;
    const modeScannedAt = current?.modes?.[current.activeMode]?.lastScannedAt ?? 0;
    if (modeScannedAt > 0) return;
    if (readStorageBool(PROGRESS_PROMPT_KEY, false)) return;
    progressPromptVisible.value = true;
  }

  function dismissProgressPrompt() {
    progressPromptVisible.value = false;
    writeStorageBool(PROGRESS_PROMPT_KEY, true);
  }

  async function confirmProgressPrompt() {
    if (!isTauri) return;
    progressSyncingPrompt.value = true;
    try {
      await invoke<QuestProgressStore>('set_quest_progress_mode', {
        mode: progressPromptMode.value,
      });
      const result = await invoke<ScanQuestLogsResult>('scan_quest_logs', {
        logsDir: settings.value.logsDir,
        mode: progressPromptMode.value,
      });
      questProgress.value = result.store;
      const msg = formatScanSummary(result, progressPromptMode.value.toUpperCase());
      if (result.skippedFiles > 0) {
        ElMessage.warning(msg);
      } else {
        ElMessage.success(msg);
      }
      dismissProgressPrompt();
    } catch (err) {
      ElMessage.error(`同步本地任务进度失败：${String(err)}`);
    } finally {
      progressSyncingPrompt.value = false;
    }
  }

  return {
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
  };
}
