import type {
  BudgetNodeDto,
  BudgetNodeKind,
  BudgetOverviewDto,
  BufferItemDto,
  BufferOperation,
  CardViewMode,
  CollectionDto,
  CommentDto,
  EnergyKind,
  LinkStatus,
  NavStateDto,
  NfrBenchmarkSuiteDto,
  ObjectCardDto,
  ObjectRelationEdgeDto,
  ObjectRelationsDto,
  ObjectType,
  PinnedEntityType,
  PinnedItemDto,
  PomodoroStatsDto,
  ProjectDto,
  ProjectGravityDto,
  ProjectLinkEntry,
  ProjectSchedule,
  ReminderInfo,
  ScheduleResultDto,
  ScheduleSlotDto,
  SemanticEdgeDto,
  SpaceSettings,
  TagDto,
  TaskStatus,
  ToolConfigDto,
  TrashedOrArchivedEntry,
} from '$lib/domain/types';

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export function getFileStreamUrl(fileId: string): string {
  return `intime-file://localhost/${fileId}`;
}

async function invokeCmd<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauriRuntime()) {
    throw { code: 'InvalidOperation', details: `Tauri runtime required for ${cmd}` };
  }
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd, args);
}

export interface CreateObjectPayload {
  type: ObjectType;
  title: string;
  description?: string;
  priority?: number;
  accentColor?: string | null;
  customIcon?: string | null;
  progressPct?: number | null;
  reminders?: ReminderInfo[];
  projectIds?: string[];
  tagIds?: string[];
  metadata?: Record<string, unknown>;
  status?: TaskStatus;
  deadlineTs?: number | null;
  isAllDay?: boolean;
  hasFixedTime?: boolean;
  scheduledStartTs?: number | null;
  scheduledEndTs?: number | null;
  durationMin?: number | null;
  energyKind?: EnergyKind;
  energyValue?: number;
  cost?: number;
  ruleFreq?: string;
  targetDurationMin?: number;
  hostOrLogin?: string;
  secretPayload?: string;
  fileMissing?: boolean;
  parentObjectId?: string | null;
  allowEmptyTitle?: boolean;
}

export interface UpdateObjectPayload {
  id: string;
  title?: string;
  description?: string;
  priority?: number;
  accentColor?: string | null;
  customIcon?: string | null;
  progressPct?: number | null;
  reminders?: ReminderInfo[];
  tagIds?: string[];
  metadata?: Record<string, unknown>;
  status?: TaskStatus;
  deadlineTs?: number | null;
  isAllDay?: boolean;
  hasFixedTime?: boolean;
  scheduledStartTs?: number | null;
  scheduledEndTs?: number | null;
  durationMin?: number | null;
  energyKind?: EnergyKind;
  energyValue?: number;
  cost?: number;
  parentObjectId?: string | null;
}

export const ipc = {
  // Space
  getSpaceSettings: () => invokeCmd<SpaceSettings>('get_space_settings'),
  updateSpaceSettings: (settings: SpaceSettings) =>
    invokeCmd<SpaceSettings>('update_space_settings', { settings }),
  resetDemoSpace: () => invokeCmd<void>('reset_demo_space'),

  // Projects
  listProjects: () => invokeCmd<ProjectDto[]>('list_projects'),
  createProject: (input: {
    parentProjectId?: string | null;
    title: string;
    icon?: string | null;
    color?: string | null;
    cardViewMode?: CardViewMode;
  }) => invokeCmd<ProjectDto>('create_project', { input }),
  updateProject: (input: {
    id: string;
    title?: string;
    icon?: string | null;
    color?: string | null;
    cardViewMode?: CardViewMode;
    showDetails?: boolean;
    schedule?: ProjectSchedule | null;
  }) => invokeCmd<ProjectDto>('update_project', { input }),
  deleteProject: (id: string) => invokeCmd<void>('delete_project', { id }),
  createProjectFromSelection: (
    parentProjectId: string | null,
    title: string,
    objectIds: string[],
    sourceProjectId: string | null,
  ) =>
    invokeCmd<ProjectDto>('create_project_from_selection', {
      parentProjectId,
      title,
      objectIds,
      sourceProjectId,
    }),

  // Objects
  listObjects: (filter?: {
    projectId?: string;
    objectType?: ObjectType;
    tagId?: string;
    inboxOnly?: boolean;
    unreadCommentsOnly?: boolean;
  }) => invokeCmd<ObjectCardDto[]>('list_objects', { filter: filter ?? {} }),
  getObjectDetail: (id: string) => invokeCmd<ObjectCardDto>('get_object_detail', { id }),
  listChildObjects: (parentObjectId: string) =>
    invokeCmd<ObjectCardDto[]>('list_child_objects', { parentObjectId }),
  createObject: (input: CreateObjectPayload) => invokeCmd<ObjectCardDto>('create_object', { input }),
  updateObject: (input: UpdateObjectPayload) => invokeCmd<ObjectCardDto>('update_object', { input }),
  updateTaskStatus: (objectId: string, status: TaskStatus) =>
    invokeCmd<ObjectCardDto>('update_task_status', { objectId, status }),
  toggleHabitDay: (objectId: string, dayIndex: number) =>
    invokeCmd<ObjectCardDto>('toggle_habit_day', { objectId, dayIndex }),
  linkObjectToProjects: (objectId: string, projectIds: string[]) =>
    invokeCmd<void>('link_object_to_projects', { objectId, projectIds }),
  setObjectProject: (objectId: string, projectId: string | null) =>
    invokeCmd<void>('set_object_project', { objectId, projectId }),
  listObjectProjects: (objectId: string) =>
    invokeCmd<ProjectLinkEntry[]>('list_object_projects', { objectId }),
  archiveObjectLinks: (objectId: string, projectIds: string[]) =>
    invokeCmd<void>('archive_object_links', { objectId, projectIds }),
  trashObjectLinks: (objectId: string, projectIds: string[]) =>
    invokeCmd<void>('trash_object_links', { objectId, projectIds }),
  restoreObjectLink: (objectId: string, projectId: string) =>
    invokeCmd<void>('restore_object_link', { objectId, projectId }),
  deleteObjectLinkPermanently: (objectId: string, projectId: string) =>
    invokeCmd<void>('delete_object_link_permanently', { objectId, projectId }),
  deleteObjectFromDevice: (objectId: string) =>
    invokeCmd<void>('delete_object_from_device', { objectId }),
  listArchivedOrTrashed: (status: LinkStatus) =>
    invokeCmd<TrashedOrArchivedEntry[]>('list_archived_or_trashed', { status }),
  addComment: (objectId: string, body: string) =>
    invokeCmd<CommentDto>('add_comment', { objectId, body }),
  listComments: (objectId: string) => invokeCmd<CommentDto[]>('list_comments', { objectId }),
  linkObjectRelation: (parentId: string, childId: string) =>
    invokeCmd<void>('link_object_relation', { parentId, childId }),
  unlinkObjectRelation: (parentId: string, childId: string) =>
    invokeCmd<void>('unlink_object_relation', { parentId, childId }),
  listObjectRelations: (objectId: string) =>
    invokeCmd<ObjectRelationsDto>('list_object_relations', { objectId }),
  listAllObjectRelations: () =>
    invokeCmd<ObjectRelationEdgeDto[]>('list_all_object_relations'),
  syncObjectMentions: (sourceId: string, targetIds: string[]) =>
    invokeCmd<void>('sync_object_mentions', { sourceId, targetIds }),
  upsertObjectEmbedding: (
    objectId: string,
    model: string,
    vector: number[],
    contentHash: string,
  ) => invokeCmd<void>('upsert_object_embedding', { objectId, model, vector, contentHash }),
  upsertObjectEmbeddingsBatch: (
    items: { objectId: string; model: string; vector: number[]; contentHash: string }[],
  ) => invokeCmd<number>('upsert_object_embeddings_batch', { items }),
  listEmbeddedHashes: () =>
    invokeCmd<Record<string, [string, string]>>('list_embedded_hashes'),
  listSemanticEdges: (minSimilarity: number) =>
    invokeCmd<SemanticEdgeDto[]>('list_semantic_edges', { minSimilarity }),
  listProjectGravities: () =>
    invokeCmd<ProjectGravityDto[]>('list_project_gravities'),
  pinSemanticEdge: (sourceId: string, targetId: string) =>
    invokeCmd<void>('pin_semantic_edge', { sourceId, targetId }),
  runNfrBenchmarks: () => invokeCmd<NfrBenchmarkSuiteDto>('run_nfr_benchmarks'),
  saveObjectFile: (objectId: string, fileName: string, bytes: number[]) =>
    invokeCmd<ObjectCardDto>('save_object_file', { objectId, fileName, bytes }),

  // Meta
  listTags: () => invokeCmd<TagDto[]>('list_tags'),
  createTag: (input: { parentTagId?: string | null; name: string; icon?: string | null; color?: string | null }) =>
    invokeCmd<TagDto>('create_tag', { input }),
  listCollections: () => invokeCmd<CollectionDto[]>('list_collections'),
  listToolConfigs: () => invokeCmd<ToolConfigDto[]>('list_tool_configs'),
  updateToolConfig: (toolId: string, icon?: string | null, color?: string | null) =>
    invokeCmd<ToolConfigDto>('update_tool_config', { toolId, icon: icon ?? null, color: color ?? null }),
  listBottomBar: () => invokeCmd<PinnedItemDto[]>('list_bottom_bar'),
  reorderPinned: (orderedIds: string[]) =>
    invokeCmd<PinnedItemDto[]>('reorder_pinned', { orderedIds }),
  swapPinnedWithBottomBar: (pinnedId: string, bottomSlotIndex: number) =>
    invokeCmd<NavStateDto>('swap_pinned_with_bottom_bar', { pinnedId, bottomSlotIndex }),
  setBottomBarSlot: (slotIndex: number, entityType: PinnedEntityType, entityId: string) =>
    invokeCmd<NavStateDto>('set_bottom_bar_slot', { slotIndex, entityType, entityId }),
  listPinned: () => invokeCmd<PinnedItemDto[]>('list_pinned'),
  pinEntity: (entityType: PinnedEntityType, entityId: string) =>
    invokeCmd<PinnedItemDto[]>('pin_entity', { entityType, entityId }),
  unpinEntity: (entityType: PinnedEntityType, entityId: string) =>
    invokeCmd<PinnedItemDto[]>('unpin_entity', { entityType, entityId }),
  listBuffer: () => invokeCmd<BufferItemDto[]>('list_buffer'),
  addToBuffer: (objectIds: string[], sourceProjectId: string | null, operation: BufferOperation) =>
    invokeCmd<BufferItemDto[]>('add_to_buffer', { objectIds, sourceProjectId, operation }),
  pasteFromBuffer: (bufferItemId: string, targetProjectId: string) =>
    invokeCmd<BufferItemDto[]>('paste_from_buffer', { bufferItemId, targetProjectId }),
  removeFromBuffer: (bufferItemId: string) =>
    invokeCmd<BufferItemDto[]>('remove_from_buffer', { bufferItemId }),
  searchObjects: (query: string, objectType?: ObjectType | null) =>
    invokeCmd<ObjectCardDto[]>('search_objects', { query, objectType: objectType ?? null }),

  // Budget
  getBudgetOverview: (startTs?: number | null, endTs?: number | null) =>
    invokeCmd<BudgetOverviewDto>('get_budget_overview', {
      startTs: startTs ?? null,
      endTs: endTs ?? null,
    }),
  createBudgetNode: (input: {
    kind: BudgetNodeKind;
    name: string;
    icon?: string | null;
    color?: string | null;
    targetAmount?: number;
    plannedMonthly?: number;
  }) => invokeCmd<BudgetNodeDto>('create_budget_node', { input }),
  updateBudgetNode: (input: {
    id: string;
    name?: string;
    icon?: string | null;
    color?: string | null;
    targetAmount?: number;
    plannedMonthly?: number;
  }) => invokeCmd<BudgetNodeDto>('update_budget_node', { input }),
  deleteBudgetNode: (id: string) => invokeCmd<void>('delete_budget_node', { id }),
  createBudgetTransaction: (input: {
    fromNodeId: string;
    toNodeId: string;
    amount: number;
    currency?: string;
    isPlanned?: boolean;
    plannedDate?: number | null;
    counterpartyName?: string | null;
    txDate?: number | null;
    comment?: string | null;
    tagIds?: string[];
    projectIds?: string[];
  }) => invokeCmd<ObjectCardDto>('create_budget_transaction', { input }),
  listNodeTransactions: (nodeId: string, startTs?: number | null, endTs?: number | null) =>
    invokeCmd<ObjectCardDto[]>('list_node_transactions', {
      nodeId,
      startTs: startTs ?? null,
      endTs: endTs ?? null,
    }),
  toggleBudgetPinnedProject: (projectId: string, pinned: boolean) =>
    invokeCmd<void>('toggle_budget_pinned_project', { projectId, pinned }),
  toggleBudgetTransactionConfirmed: (objectId: string, confirmed: boolean) =>
    invokeCmd<ObjectCardDto>('toggle_budget_transaction_confirmed', { objectId, confirmed }),
  listProjectTransactions: (projectId: string, startTs?: number | null, endTs?: number | null) =>
    invokeCmd<ObjectCardDto[]>('list_project_transactions', {
      projectId,
      startTs: startTs ?? null,
      endTs: endTs ?? null,
    }),
  updateBudgetTransaction: (
    objectId: string,
    accountNodeId: string,
    signedAmount: number,
    txDate?: number | null,
    confirmed?: boolean | null,
  ) =>
    invokeCmd<ObjectCardDto>('update_budget_transaction', {
      objectId,
      accountNodeId,
      signedAmount,
      txDate: txDate ?? null,
      confirmed: confirmed ?? null,
    }),

  // Scheduler & Pomodoro
  getDailySchedule: () => invokeCmd<ScheduleSlotDto[]>('get_daily_schedule'),
  generateDailySchedule: (nowMinute?: number, dayStartTs?: number) =>
    invokeCmd<ScheduleResultDto>('generate_daily_schedule', {
      nowMinute: nowMinute ?? null,
      dayStartTs: dayStartTs ?? null,
    }),
  replanOnDrift: (taskId: string, driftMinutes: number, nowMinute?: number, dayStartTs?: number) =>
    invokeCmd<ScheduleResultDto>('replan_on_drift', {
      taskId,
      driftMinutes,
      nowMinute: nowMinute ?? null,
      dayStartTs: dayStartTs ?? null,
    }),
  recordPomodoroSession: (
    taskObjectId: string | null,
    tPlanned: number,
    tActual: number,
    interruptions: number,
  ) =>
    invokeCmd<PomodoroStatsDto>('record_pomodoro_session', {
      taskObjectId,
      tPlanned,
      tActual,
      interruptions,
    }),
  getPomodoroStats: () => invokeCmd<PomodoroStatsDto>('get_pomodoro_stats'),
};
