import type { ScheduleSlot, TaskItem } from '$lib/domain/types';

function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

async function callCommand<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauriRuntime()) {
    throw new Error(`Середовище браузера без нативного ядра Tauri: команда ${cmd} недоступна.`);
  }
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd, args);
}

export const ipcBridge = {
  async listTasks(): Promise<TaskItem[]> {
    if (!isTauriRuntime()) return [];
    return callCommand<TaskItem[]>('list_tasks');
  },

  async createTask(payload: {
    title: string;
    category: string;
    plannedMinutes: number;
    cognitiveLoad: number;
    cost: number;
    deadlineTs: number | null;
  }): Promise<TaskItem> {
    return callCommand<TaskItem>('create_task', { payload });
  },

  async generateSchedule(): Promise<ScheduleSlot[]> {
    if (!isTauriRuntime()) return [];
    return callCommand<ScheduleSlot[]>('generate_daily_schedule');
  },

  async handlePomodoroDrift(taskId: string, driftMinutes: number): Promise<ScheduleSlot[]> {
    return callCommand<ScheduleSlot[]>('replan_on_drift', { taskId, driftMinutes });
  },
};
