import type { ActiveView, PomodoroState, ScheduleSlot, TaskItem } from '$lib/domain/types';
import { ipcBridge } from '$lib/infrastructure/ipc';

class WorkspaceStore {
  activeView = $state<ActiveView>('today');
  tasks = $state<TaskItem[]>([]);
  slots = $state<ScheduleSlot[]>([]);
  focusMode = $state(false);
  isBusy = $state(false);
  lastError = $state<string | null>(null);

  pomodoro = $state<PomodoroState>({
    activeTaskId: null,
    activeTaskTitle: 'Оберіть завдання для фокусування',
    remainingSeconds: 25 * 60,
    plannedSeconds: 25 * 60,
    isRunning: false,
    interruptions: 0,
  });

  activeTasks = $derived(this.tasks.filter((t) => t.status !== 'Backlog'));
  backlogTasks = $derived(this.tasks.filter((t) => t.status === 'Backlog'));

  async bootstrap(): Promise<void> {
    this.isBusy = true;
    this.lastError = null;
    try {
      this.tasks = await ipcBridge.listTasks();
    } catch (err) {
      this.lastError = err instanceof Error ? err.message : 'Помилка ініціалізації';
    } finally {
      this.isBusy = false;
    }
  }

  async runAutoSchedule(): Promise<void> {
    this.isBusy = true;
    this.lastError = null;
    try {
      this.slots = await ipcBridge.generateSchedule();
    } catch (err) {
      this.lastError = err instanceof Error ? err.message : 'Не вдалося побудувати розклад';
    } finally {
      this.isBusy = false;
    }
  }
}

export const workspace = new WorkspaceStore();
