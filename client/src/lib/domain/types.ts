export type TaskStatus = 'Active' | 'Backlog' | 'Scheduled' | 'Completed' | 'Overdue';

export type SlotType = 'FixedEvent' | 'Habit' | 'Task' | 'Buffer' | 'Rest';

export type ActiveView = 'today' | 'tasks' | 'goals' | 'notes' | 'finance' | 'backlog';

export interface TaskItem {
  id: string;
  title: string;
  category: string;
  plannedMinutes: number;
  adjustedMinutes: number;
  deadlineTs: number | null;
  cognitiveLoad: number;
  cost: number;
  status: TaskStatus;
  weightW: number;
  semanticScore: number;
  financialOk: boolean;
}

export interface ScheduleSlot {
  id: string;
  startMinute: number;
  endMinute: number;
  slotType: SlotType;
  refId: string | null;
  title: string;
  isHard: boolean;
  bufferAfterMinutes: number;
}

export interface PomodoroState {
  activeTaskId: string | null;
  activeTaskTitle: string;
  remainingSeconds: number;
  plannedSeconds: number;
  isRunning: boolean;
  interruptions: number;
}
