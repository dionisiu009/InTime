import type {
  EnergyCurvePoint,
  ObjectCardDto,
  PomodoroStatsDto,
  ScheduleResultDto,
  ScheduleSlotDto,
} from '$lib/domain/types';
import { calculateEnergy } from '$lib/domain/energyLevels';
import { computeTaskProgress, countSubtasks, normalizeSubtasks } from '$lib/domain/taskProgress';
import { ipc, isTauriRuntime } from '$lib/infrastructure/ipc';
import { appStore } from './appStore.svelte';
import { workspaceStore } from './workspaceStore.svelte';

class SchedulerStore {
  scheduleResult = $state<ScheduleResultDto | null>(null);
  slots = $state<ScheduleSlotDto[]>([]);
  stats = $state<PomodoroStatsDto>({
    totalSessions: 0,
    globalKErr: 1.15,
    lastSessionEndedAt: null,
  });

  // Focus / Pomodoro timer state
  timerMode = $state<'pomodoro' | 'stopwatch'>('stopwatch');
  activeTaskId = $state<string | null>(null);
  plannedMinutes = $state(25);
  remainingSeconds = $state(25 * 60);
  elapsedSeconds = $state(0);
  isRunning = $state(false);
  interruptions = $state(0);

  private timerHandle: ReturnType<typeof setInterval> | null = null;

  async load(): Promise<void> {
    if (!isTauriRuntime()) return;
    try {
      this.stats = await ipc.getPomodoroStats();
      this.syncFromObjects(workspaceStore.allObjects, appStore.settings.dailyEnergyBudget);
    } catch (err) {
      appStore.showError(err);
    }
  }

  private getLocalTimeContext(): { nowMinute: number; dayStartTs: number } {
    const now = new Date();
    const nowMinute = now.getHours() * 60 + now.getMinutes();
    const dayStartTs = Math.floor(
      new Date(now.getFullYear(), now.getMonth(), now.getDate(), 0, 0, 0).getTime() / 1000,
    );
    return { nowMinute, dayStartTs };
  }

  async generateDay(): Promise<void> {
    if (!isTauriRuntime()) return;
    try {
      const { nowMinute, dayStartTs } = this.getLocalTimeContext();
      const res = await ipc.generateDailySchedule(nowMinute, dayStartTs);
      this.scheduleResult = res;
      await Promise.all([
        workspaceStore.refreshAllObjects(),
        workspaceStore.refreshActiveFeed(),
      ]);
      this.syncFromObjects(workspaceStore.allObjects, appStore.settings.dailyEnergyBudget);
    } catch (err) {
      appStore.showError(err);
    }
  }

  async replanDrift(driftMinutes = 15): Promise<void> {
    if (!isTauriRuntime() || !this.activeTaskId) return;
    try {
      const { nowMinute, dayStartTs } = this.getLocalTimeContext();
      const res = await ipc.replanOnDrift(this.activeTaskId, driftMinutes, nowMinute, dayStartTs);
      this.scheduleResult = res;
      this.slots = res.slots;
      await Promise.all([
        workspaceStore.refreshAllObjects(),
        workspaceStore.refreshActiveFeed(),
      ]);
    } catch (err) {
      appStore.showError(err);
    }
  }

  private rebuildEnergyResult(
    nextSlots: ScheduleSlotDto[],
    dailyBudget: number,
  ): { energyCurve: EnergyCurvePoint[]; remainingEnergy: number } {
    const energyCurve: EnergyCurvePoint[] = [];
    let curE = dailyBudget;
    energyCurve.push({ minute: 0, energy: curE });
    for (const s of nextSlots) {
      if (s.slotType !== 'sleep' && s.energyDelta !== 0) {
        curE += s.energyDelta;
        energyCurve.push({ minute: s.endMinute, energy: curE });
      }
    }
    if (energyCurve.length === 0 || energyCurve[energyCurve.length - 1].minute < 1440) {
      energyCurve.push({ minute: 1440, energy: curE });
    }
    return { energyCurve, remainingEnergy: curE };
  }

  previewSlotChange(
    refId: string,
    startMinute: number,
    endMinute: number,
    dailyBudget: number,
  ): void {
    const dur = Math.max(5, endMinute - startMinute);
    const nextSlots = this.slots
      .map((s) =>
        s.refId === refId
          ? {
              ...s,
              startMinute,
              endMinute,
              isHard: true,
              energyDelta: calculateEnergy(dur, s.energyKind).signed,
            }
          : s,
      )
      .sort((a, b) => a.startMinute - b.startMinute || a.endMinute - b.endMinute || a.id.localeCompare(b.id));

    const { energyCurve, remainingEnergy } = this.rebuildEnergyResult(nextSlots, dailyBudget);
    this.slots = nextSlots;
    this.scheduleResult = {
      slots: nextSlots,
      energyCurve,
      initialEnergy: dailyBudget,
      remainingEnergy,
      unscheduled: this.scheduleResult?.unscheduled ?? [],
    };
  }

  syncFromObjects(allObjects: ObjectCardDto[], dailyBudget: number): void {
    const { dayStartTs } = this.getLocalTimeContext();
    const dayEndTs = dayStartTs + 86_400;

    const scheduledParentHasEnergy = new Set<string>();
    const rawItems: Array<{
      obj: ObjectCardDto;
      startMinute: number;
      endMinute: number;
      slotType: ScheduleSlotDto['slotType'];
      isHard: boolean;
      energyKind: ObjectCardDto['task'] extends infer T ? (T extends { energyKind: infer E } ? E : never) : never;
      rawDelta: number;
      projectId: string | null;
      parentObjectId: string | null;
    }> = [];

    for (const obj of allObjects) {
      if (obj.type !== 'task' || !obj.task || obj.task.status === 'wont_do' || obj.task.isAllDay) {
        continue;
      }
      const sTs = obj.task.scheduledStartTs;
      if (sTs === null || sTs < dayStartTs || sTs >= dayEndTs) {
        continue;
      }

      const startMinute = Math.min(1435, Math.max(0, Math.round((sTs - dayStartTs) / 60)));
      const eTs = obj.task.scheduledEndTs;
      let endMinute: number;
      if (eTs !== null && eTs > sTs) {
        endMinute = Math.min(1440, Math.max(startMinute + 5, Math.round((eTs - dayStartTs) / 60)));
      } else {
        const durFallback = obj.task.durationMin ?? 30;
        endMinute = Math.min(1440, Math.max(startMinute + 5, startMinute + durFallback));
      }

      const dur = Math.max(5, endMinute - startMinute);
      const energyKind = obj.task.energyKind;
      const isHard = obj.task.hasFixedTime;
      const slotType: ScheduleSlotDto['slotType'] = isHard
        ? 'fixed_event'
        : energyKind === 'lotus'
          ? 'lotus'
          : 'task';
      const rawDelta = calculateEnergy(dur, energyKind).signed;
      const projectId =
        obj.projectIds?.[0] ?? (obj.projectId && obj.projectId !== 'inbox' ? obj.projectId : null);
      const parentObjectId = obj.parentObjectId ?? obj.task.parentTaskId ?? null;

      if (rawDelta !== 0) {
        scheduledParentHasEnergy.add(obj.id);
      }
      rawItems.push({
        obj,
        startMinute,
        endMinute,
        slotType,
        isHard,
        energyKind,
        rawDelta,
        projectId,
        parentObjectId,
      });
    }

    const nextSlots: ScheduleSlotDto[] = rawItems.map((item) => ({
      id: `obj-${item.obj.id}`,
      startMinute: item.startMinute,
      endMinute: item.endMinute,
      slotType: item.slotType,
      refId: item.obj.id,
      title: item.obj.title,
      isHard: item.isHard,
      bufferAfterMinutes: 0,
      energyKind: item.energyKind,
      energyDelta:
        item.parentObjectId && scheduledParentHasEnergy.has(item.parentObjectId) ? 0 : item.rawDelta,
      projectId: item.projectId,
      parentObjectId: item.parentObjectId,
    }));

    nextSlots.sort(
      (a, b) => a.startMinute - b.startMinute || a.endMinute - b.endMinute || a.id.localeCompare(b.id),
    );

    const existingUnscheduled = this.scheduleResult?.unscheduled ?? [];
    if (nextSlots.length === 0) {
      const targetResult =
        existingUnscheduled.length > 0
          ? {
              slots: [],
              energyCurve: [],
              initialEnergy: dailyBudget,
              remainingEnergy: dailyBudget,
              unscheduled: existingUnscheduled,
            }
          : null;
      if (
        this.slots.length === 0 &&
        JSON.stringify(this.scheduleResult) === JSON.stringify(targetResult)
      ) {
        return;
      }
      this.slots = [];
      this.scheduleResult = targetResult;
      return;
    }

    const { energyCurve, remainingEnergy } = this.rebuildEnergyResult(nextSlots, dailyBudget);
    const sameSlots = JSON.stringify(this.slots) === JSON.stringify(nextSlots);
    const sameCurve =
      this.scheduleResult !== null &&
      this.scheduleResult.remainingEnergy === remainingEnergy &&
      this.scheduleResult.initialEnergy === dailyBudget &&
      JSON.stringify(this.scheduleResult.energyCurve) === JSON.stringify(energyCurve);

    if (sameSlots && sameCurve) return;

    this.slots = nextSlots;
    this.scheduleResult = {
      slots: nextSlots,
      energyCurve,
      initialEnergy: dailyBudget,
      remainingEnergy,
      unscheduled: existingUnscheduled,
    };
  }

  selectTask(taskId: string | null, durationMin = 25): void {
    this.pauseTimer();
    this.activeTaskId = taskId;
    this.plannedMinutes = durationMin;
    this.remainingSeconds = durationMin * 60;
    this.elapsedSeconds = 0;
    this.interruptions = 0;
  }

  setTimerMode(mode: 'pomodoro' | 'stopwatch'): void {
    this.pauseTimer();
    this.timerMode = mode;
    this.elapsedSeconds = 0;
    this.remainingSeconds = this.plannedMinutes * 60;
    this.interruptions = 0;
  }

  resetTimer(): void {
    this.pauseTimer();
    this.elapsedSeconds = 0;
    this.remainingSeconds = this.plannedMinutes * 60;
    this.interruptions = 0;
  }

  startTimer(): void {
    if (this.isRunning) return;
    this.isRunning = true;
    this.timerHandle = setInterval(() => {
      if (this.timerMode === 'stopwatch') {
        this.elapsedSeconds += 1;
      } else if (this.remainingSeconds > 0) {
        this.remainingSeconds -= 1;
      } else {
        this.pauseTimer();
      }
    }, 1000);
  }

  pauseTimer(): void {
    this.isRunning = false;
    if (this.timerHandle) {
      clearInterval(this.timerHandle);
      this.timerHandle = null;
    }
  }

  addInterruption(): void {
    this.interruptions += 1;
  }

  async finishSession(): Promise<void> {
    this.pauseTimer();
    const rawSec =
      this.timerMode === 'stopwatch'
        ? this.elapsedSeconds
        : this.plannedMinutes * 60 - this.remainingSeconds;
    const elapsedMin = Math.max(1, Math.round(rawSec / 60) || this.plannedMinutes);
    if (isTauriRuntime()) {
      try {
        this.stats = await ipc.recordPomodoroSession(
          this.activeTaskId,
          this.plannedMinutes,
          elapsedMin,
          this.interruptions,
        );
        if (this.activeTaskId) {
          const taskObj = await ipc.getObjectDetail(this.activeTaskId);
          const meta = { ...(taskObj.metadata ?? {}) };
          const prevFocused = typeof meta.focusedMin === 'number' ? meta.focusedMin : 0;
          const nextFocused = prevFocused + elapsedMin;
          const prevCompleted = typeof meta.pomoCompleted === 'number' ? meta.pomoCompleted : 0;
          const pomoCount = typeof meta.pomoCount === 'number' ? meta.pomoCount : 1;
          const nextCompleted = prevCompleted + 1;
          meta.focusedMin = nextFocused;
          meta.pomoCompleted = nextCompleted;
          meta.pomodoroSessions = `${nextCompleted}/${pomoCount}`;
          const subtasks = normalizeSubtasks(meta.subtasks);
          const counts = countSubtasks(subtasks);
          const breakdown = computeTaskProgress({
            subtasksDone: counts.done,
            subtasksTotal: counts.total,
            focusedMin: nextFocused,
            plannedMin: taskObj.task?.durationMin ?? this.plannedMinutes,
          });
          await workspaceStore.updateObject({
            id: taskObj.id,
            progressPct: breakdown.totalPct,
            metadata: meta,
          });
        }
      } catch (err) {
        appStore.showError(err);
      }
    }
    this.elapsedSeconds = 0;
    this.remainingSeconds = this.plannedMinutes * 60;
    this.interruptions = 0;
  }
}

export const schedulerStore = new SchedulerStore();
