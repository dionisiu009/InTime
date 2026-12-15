export type ObjectType =
  | 'task'
  | 'note'
  | 'habit'
  | 'person'
  | 'transaction'
  | 'file'
  | 'meeting'
  | 'voice_note'
  | 'link'
  | 'significant_date'
  | 'book'
  | 'secret';

export type TaskStatus = 'todo' | 'in_progress' | 'done' | 'wont_do';
export type ScheduleState = 'unscheduled' | 'scheduled' | 'backlog';
export type EnergyKind = 'neutral' | 'lotus' | 'bolt_1' | 'bolt_2' | 'bolt_3';
export type CardViewMode = 'compact' | 'medium' | 'large';
export type LinkStatus = 'active' | 'archived' | 'trashed';
export type BudgetNodeKind = 'income' | 'account' | 'goal' | 'expense' | 'debt' | 'debt_in' | 'debt_out';
export type BufferOperation = 'cut' | 'copy';
export type PinnedEntityType = 'object' | 'object_type' | 'tool' | 'project' | 'tag' | 'collection';
export type Chronotype = 'lark' | 'normal' | 'owl';
export type UnscheduledCode =
  | 'InsufficientTime'
  | 'InsufficientEnergy'
  | 'DeadlineConflict'
  | 'InsufficientBudget'
  | 'DeepWorkLimit';
export type SlotType =
  | 'fixed_event'
  | 'habit'
  | 'task'
  | 'lotus'
  | 'sleep'
  | 'buffer'
  | 'project_container';

export type AppErrorCode =
  | 'NotFound'
  | 'ValidationFailed'
  | 'DatabaseError'
  | 'FileNotFound'
  | 'DeadlineConflict'
  | 'InsufficientTime'
  | 'InsufficientEnergy'
  | 'InvalidOperation'
  | 'IoError'
  | 'SerializationError'
  | 'LockPoisoned';

export interface SpaceSettings {
  spaceId: string;
  spaceName: string;
  spacePath: string;
  locale: string;
  accentColor: string;
  currency: string;
  profileNickname: string;
  defaultCardViewMode: CardViewMode;
  dailyEnergyBudget: number;
  sleepStartMin: number;
  sleepEndMin: number;
  chronotype: Chronotype;
  morningRitualMin: number;
  eveningRitualMin: number;
  defaultSleepStartMin: number;
  defaultSleepEndMin: number;
  sleepHiddenToday: boolean;
  serverEndpointId: string | null;
  cacheLimitGb: number;
  embeddingApiKeys?: string[];
  embeddingModel?: string;
  syncServerUrl?: string;
}

export interface ReminderInfo {
  kind: 'alarm' | 'bell' | string;
  offsetMinutes: number;
}

export interface TagDto {
  id: string;
  parentTagId: string | null;
  name: string;
  icon: string | null;
  color: string | null;
}

export interface WeekSchedule {
  days: number[]; // ISO weekdays 1 (Mon) .. 7 (Sun)
  startMin: number;
  endMin: number;
}

export type ProjectSchedule =
  | {
      mode: 'weekly';
      startDate: string;
      weeks: WeekSchedule[];
    }
  | {
      mode: 'cycle';
      workDays: number;
      offDays: number;
      anchorDate: string;
      startMin: number;
      endMin: number;
    };

export interface ProjectDto {
  id: string;
  parentProjectId: string | null;
  title: string;
  icon: string | null;
  color: string | null;
  cardViewMode: CardViewMode;
  showDetails: boolean;
  sortOrder: number;
  itemCount: number;
  schedule?: ProjectSchedule | null;
}

export interface TaskExtDto {
  status: TaskStatus;
  scheduleState: ScheduleState;
  deadlineTs: number | null;
  isAllDay: boolean;
  hasFixedTime: boolean;
  scheduledStartTs: number | null;
  scheduledEndTs: number | null;
  durationMin: number | null;
  energyKind: EnergyKind;
  energyValue: number;
  cost: number;
  priorityW: number;
  parentTaskId: string | null;
}

export interface HabitExtDto {
  ruleFreq: string;
  currentStreak: number;
  bestStreak: number;
  weekLog: boolean[];
  targetDurationMin: number;
}

export interface TransactionExtDto {
  fromNodeId: string;
  fromNodeName: string;
  toNodeId: string;
  toNodeName: string;
  direction: 'income' | 'expense' | 'transfer';
  amount: number;
  currency: string;
  isPlanned: boolean;
  plannedDate: number | null;
  counterpartyName: string | null;
  txDate: number;
  confirmed: boolean;
}

export interface SecretExtDto {
  hostOrLogin: string;
  maskedPreview: string;
  requireBiometrics: boolean;
  syncToCloud: boolean;
  rotationDate: number | null;
  nextCheckDate: number | null;
}

export interface ObjectCardDto {
  id: string;
  type: ObjectType;
  title: string;
  description: string;
  priority: number;
  accentColor: string | null;
  customIcon: string | null;
  progressPct: number | null;
  reminders: ReminderInfo[];
  createdBy: string;
  createdAt: number;
  updatedAt: number;
  createdPlatform: string;
  fileId: string | null;
  parentObjectId: string | null;
  parentObjectTitle: string | null;
  fileMissing: boolean;
  isCutInBuffer: boolean;
  commentsCount: number;
  tags: TagDto[];
  projectId: string;
  projectIds: string[];
  metadata: Record<string, unknown>;
  task: TaskExtDto | null;
  habit: HabitExtDto | null;
  transaction: TransactionExtDto | null;
  secret: SecretExtDto | null;
}

export interface ProjectLinkEntry {
  projectId: string;
  projectTitle: string;
  projectIcon: string | null;
  projectColor: string | null;
  linkStatus: LinkStatus;
  trashedAt: number | null;
}

export interface TrashedOrArchivedEntry {
  projectId: string;
  projectTitle: string;
  linkStatus: LinkStatus;
  trashedAt: number | null;
  object: ObjectCardDto;
}

export interface ObjectRelationsDto {
  parents: ObjectCardDto[];
  children: ObjectCardDto[];
}

export interface ObjectRelationEdgeDto {
  parentId: string;
  childId: string;
}

export interface SemanticEdgeDto {
  sourceId: string;
  targetId: string;
  similarity: number;
  model: string;
}

export interface ProjectGravityDto {
  objectId: string;
  projectId: string;
  similarity: number;
}

export interface CspBenchmarkRowDto {
  taskCount: number;
  horizonDays: number;
  elapsedMs: number;
  hardCollisions: number;
  fragmentationPct: number;
  minDayEnergy: number;
  minEveningEnergy: number;
  placedCount: number;
  lotusCount: number;
  passed: boolean;
}

export interface SqliteBenchmarkRowDto {
  operation: string;
  iterations: number;
  avgMs: number;
  p50Ms: number;
  p95Ms: number;
  p99Ms: number;
  opsPerSec: number;
  passed: boolean;
}

export interface NfrBenchmarkSuiteDto {
  cspRows: CspBenchmarkRowDto[];
  sqliteRows: SqliteBenchmarkRowDto[];
}

export interface CollectionDto {
  id: string;
  name: string;
  icon: string | null;
  color: string | null;
  filterAst: Record<string, unknown>;
  sortConfig: Record<string, unknown>;
}

export interface PinnedItemDto {
  id: string;
  entityType: PinnedEntityType;
  entityId: string;
  label: string;
  icon: string | null;
  color: string | null;
  sortOrder: number;
}

export interface ToolConfigDto {
  toolId: string;
  icon: string;
  color: string;
}

export interface NavStateDto {
  pinned: PinnedItemDto[];
  bottomBar: PinnedItemDto[];
}

export interface BufferItemDto {
  id: string;
  object: ObjectCardDto;
  sourceProjectId: string | null;
  sourceProjectTitle: string | null;
  operation: BufferOperation;
  createdAt: number;
}

export interface CommentDto {
  id: string;
  objectId: string;
  authorId: string;
  body: string;
  createdAt: number;
  isUnread: boolean;
}

export interface BudgetNodeDto {
  id: string;
  kind: BudgetNodeKind;
  name: string;
  icon: string | null;
  color: string | null;
  targetAmount: number;
  plannedMonthly: number;
  actualAmount: number;
  plannedAmount: number;
  isSystem: boolean;
  sortOrder: number;
}

export interface BudgetProjectSummaryDto {
  projectId: string;
  title: string;
  icon: string | null;
  color: string | null;
  budgetPinned: boolean;
  incomeActual: number;
  incomePlanned: number;
  expenseActual: number;
  expensePlanned: number;
  netProfit: number;
}

export interface PersonDebtDto {
  name: string;
  netAmount: number;
}

export interface BudgetDebtSummaryDto {
  owedToMe: number;
  iOwe: number;
  byPerson: PersonDebtDto[];
}

export interface BudgetOverviewDto {
  currency: string;
  totalIncomeMonth: number;
  totalAccountsBalance: number;
  totalExpenseMonth: number;
  nodes: BudgetNodeDto[];
  recentTransactions: ObjectCardDto[];
  projects: BudgetProjectSummaryDto[];
  debtSummary: BudgetDebtSummaryDto;
  totalTransactionsCount: number;
  rangeStartTs: number | null;
  rangeEndTs: number | null;
}

export interface ScheduleSlotDto {
  id: string;
  startMinute: number;
  endMinute: number;
  slotType: SlotType;
  refId: string | null;
  title: string;
  isHard: boolean;
  bufferAfterMinutes: number;
  energyKind: EnergyKind;
  energyDelta: number;
  projectId: string | null;
  parentObjectId?: string | null;
}

export interface EnergyCurvePoint {
  minute: number;
  energy: number;
}

export interface UnscheduledItem {
  objectId: string;
  title: string;
  code: UnscheduledCode;
  energyDelta: number;
  durationMin: number;
}

export interface ScheduleResultDto {
  slots: ScheduleSlotDto[];
  energyCurve: EnergyCurvePoint[];
  initialEnergy: number;
  remainingEnergy: number;
  unscheduled: UnscheduledItem[];
}

export interface PomodoroStatsDto {
  totalSessions: number;
  globalKErr: number;
  lastSessionEndedAt: number | null;
}

export type ToolId =
  | 'tasks'
  | 'focus'
  | 'budget'
  | 'graph'
  | 'tests'
  | 'search'
  | 'unread_comments'
  | 'archive'
  | 'trash';

export type TabTarget =
  | { kind: 'tool'; toolId: ToolId }
  | { kind: 'project'; projectId: string }
  | { kind: 'object_type'; objectType: ObjectType }
  | { kind: 'tag'; tagId: string }
  | { kind: 'collection'; collectionId: string };

export interface WorkspaceTab {
  id: string;
  title: string;
  icon: string | null;
  color: string | null;
  target: TabTarget;
}
