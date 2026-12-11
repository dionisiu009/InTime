import type {
  BufferItemDto,
  BufferOperation,
  CardViewMode,
  CollectionDto,
  LinkStatus,
  ObjectCardDto,
  ObjectType,
  PinnedEntityType,
  PinnedItemDto,
  ProjectDto,
  TabTarget,
  TagDto,
  TaskStatus,
  ToolConfigDto,
  TrashedOrArchivedEntry,
  WorkspaceTab,
} from '$lib/domain/types';
import { i18n } from '$lib/i18n/index.svelte';
import { pushObjectsToServer } from '$lib/infrastructure/embeddings';
import { ipc, isTauriRuntime, type CreateObjectPayload, type UpdateObjectPayload } from '$lib/infrastructure/ipc';
import { appStore } from './appStore.svelte';

function makeTabId(): string {
  return `tab-${Math.random().toString(36).slice(2, 9)}`;
}

class WorkspaceStore {
  projects = $state<ProjectDto[]>([]);
  objects = $state<ObjectCardDto[]>([]);
  allObjects = $state<ObjectCardDto[]>([]);
  inboxObjects = $state<ObjectCardDto[]>([]);
  bufferItems = $state<BufferItemDto[]>([]);
  pinnedItems = $state<PinnedItemDto[]>([]);
  bottomBarItems = $state<PinnedItemDto[]>([]);
  toolConfigs = $state<ToolConfigDto[]>([]);
  activeTaskEditorId = $state<string | null>(null);
  editorHistory = $state<string[]>([]);
  tags = $state<TagDto[]>([]);
  collections = $state<CollectionDto[]>([]);
  archivedEntries = $state<TrashedOrArchivedEntry[]>([]);
  trashedEntries = $state<TrashedOrArchivedEntry[]>([]);

  private syncTimer: ReturnType<typeof setTimeout> | null = null;
  private pendingSyncDeletedIds = new Set<string>();

  tabs = $state<WorkspaceTab[]>([
    {
      id: 'tab-tasks',
      title: 'tool.tasks',
      icon: 'calendar',
      color: '#FF7A00',
      target: { kind: 'tool', toolId: 'tasks' },
    },
  ]);
  activeTabId = $state('tab-tasks');
  history = $state<TabTarget[]>([{ kind: 'tool', toolId: 'tasks' }]);
  historyIndex = $state(0);

  selectedIds = $state<string[]>([]);
  isSelectionMode = $derived(this.selectedIds.length > 0);
  selectedSet = $derived(new Set(this.selectedIds));

  activeTab = $derived(this.tabs.find((t) => t.id === this.activeTabId) ?? this.tabs[0]);
  activeProject = $derived(
    this.activeTab?.target.kind === 'project'
      ? this.projects.find((p) => p.id === (this.activeTab.target as { kind: 'project'; projectId: string }).projectId) ?? null
      : null,
  );

  canGoBack = $derived(this.historyIndex > 0);
  canGoForward = $derived(this.historyIndex < this.history.length - 1);

  resolveTabTitle(tab: WorkspaceTab): string {
    const t = tab.target;
    if (t.kind === 'tool') return i18n.t(`tool.${t.toolId}`);
    if (t.kind === 'object_type') return i18n.t(`type.${t.objectType}`);
    if (t.kind === 'project') {
      return this.projects.find((p) => p.id === t.projectId)?.title ?? tab.title;
    }
    if (t.kind === 'tag') {
      return this.tags.find((tg) => tg.id === t.tagId)?.name ?? tab.title;
    }
    if (t.kind === 'collection') {
      return this.collections.find((c) => c.id === t.collectionId)?.name ?? tab.title;
    }
    return tab.title;
  }

  resolveTabIcon(tab: WorkspaceTab): string | null {
    const t = tab.target;
    if (t.kind === 'tool') {
      return this.getToolConfig(t.toolId).icon ?? tab.icon;
    }
    if (t.kind === 'project') {
      return this.projects.find((p) => p.id === t.projectId)?.icon ?? tab.icon;
    }
    if (t.kind === 'tag') {
      return this.tags.find((tg) => tg.id === t.tagId)?.icon ?? tab.icon;
    }
    if (t.kind === 'collection') {
      return this.collections.find((c) => c.id === t.collectionId)?.icon ?? tab.icon;
    }
    return tab.icon;
  }

  resolveTabColor(tab: WorkspaceTab): string | null {
    const t = tab.target;
    if (t.kind === 'tool') {
      return this.getToolConfig(t.toolId).color ?? tab.color;
    }
    if (t.kind === 'project') {
      return this.projects.find((p) => p.id === t.projectId)?.color ?? tab.color;
    }
    if (t.kind === 'tag') {
      return this.tags.find((tg) => tg.id === t.tagId)?.color ?? tab.color;
    }
    if (t.kind === 'collection') {
      return this.collections.find((c) => c.id === t.collectionId)?.color ?? tab.color;
    }
    return tab.color;
  }

  async bootstrap(): Promise<void> {
    if (!isTauriRuntime()) return;
    await Promise.all([
      this.refreshMeta(),
      this.refreshActiveFeed(),
      this.refreshAllObjects(),
    ]);
    this.scheduleServerSync();
  }

  scheduleServerSync(deletedId?: string): void {
    if (!isTauriRuntime()) return;
    if (deletedId) {
      this.pendingSyncDeletedIds.add(deletedId);
    }
    if (this.syncTimer) {
      clearTimeout(this.syncTimer);
    }
    this.syncTimer = setTimeout(() => {
      this.syncTimer = null;
      const deletedList = [...this.pendingSyncDeletedIds];
      this.pendingSyncDeletedIds.clear();
      void pushObjectsToServer(
        appStore.settings.syncServerUrl,
        appStore.settings.spaceId,
        this.allObjects,
        appStore.settings.embeddingApiKeys ?? [],
        deletedList,
      );
    }, 1800);
  }

  getToolConfig(toolId: string): ToolConfigDto {
    const found = this.toolConfigs.find((t) => t.toolId === toolId);
    if (found) return found;
    const defaults: Record<string, ToolConfigDto> = {
      search: { toolId: 'search', icon: 'search', color: '#4B8BFF' },
      tasks: { toolId: 'tasks', icon: 'calendar', color: '#FF7A00' },
      focus: { toolId: 'focus', icon: 'timer', color: '#F5B731' },
      budget: { toolId: 'budget', icon: 'wallet', color: '#6BD968' },
      graph: { toolId: 'graph', icon: 'waypoints', color: '#A78BFA' },
      tests: { toolId: 'tests', icon: 'activity', color: '#38BDF8' },
      unread_comments: { toolId: 'unread_comments', icon: 'message-square-dot', color: '#38BDF8' },
      archive: { toolId: 'archive', icon: 'archive', color: '#8E8E93' },
      trash: { toolId: 'trash', icon: 'trash-2', color: '#EF4444' },
    };
    return defaults[toolId] ?? { toolId, icon: 'circle-dot', color: '#FF7A00' };
  }

  async refreshMeta(): Promise<void> {
    if (!isTauriRuntime()) return;
    try {
      const [projects, tags, collections, pinned, bottomBar, toolConfigs, buffer, inbox] = await Promise.all([
        ipc.listProjects(),
        ipc.listTags(),
        ipc.listCollections(),
        ipc.listPinned(),
        ipc.listBottomBar(),
        ipc.listToolConfigs(),
        ipc.listBuffer(),
        ipc.listObjects({ inboxOnly: true }),
      ]);
      this.projects = projects;
      this.tags = tags;
      this.collections = collections;
      this.pinnedItems = pinned;
      this.bottomBarItems = bottomBar;
      this.toolConfigs = toolConfigs;
      this.bufferItems = buffer;
      this.inboxObjects = inbox;
    } catch (err) {
      appStore.showError(err);
    }
  }

  async refreshAllObjects(): Promise<void> {
    if (!isTauriRuntime()) return;
    try {
      this.allObjects = await ipc.listObjects({});
    } catch (err) {
      appStore.showError(err);
    }
  }

  async refreshActiveFeed(): Promise<void> {
    if (!isTauriRuntime()) return;
    const target = this.activeTab?.target;
    if (!target) return;
    try {
      if (target.kind === 'project') {
        this.objects = await ipc.listObjects({ projectId: target.projectId });
      } else if (target.kind === 'object_type') {
        this.objects = await ipc.listObjects({ objectType: target.objectType });
      } else if (target.kind === 'tag') {
        this.objects = await ipc.listObjects({ tagId: target.tagId });
      } else if (target.kind === 'collection') {
        const col = this.collections.find((c) => c.id === target.collectionId);
        const all = await ipc.listObjects({});
        this.objects = this.applyCollectionFilter(all, col?.filterAst ?? {});
      } else if (target.kind === 'tool') {
        if (target.toolId === 'tasks') {
          this.objects = await ipc.listObjects({ objectType: 'task' });
        } else if (target.toolId === 'unread_comments') {
          this.objects = await ipc.listObjects({ unreadCommentsOnly: true });
        } else if (target.toolId === 'archive') {
          this.archivedEntries = await ipc.listArchivedOrTrashed('archived');
        } else if (target.toolId === 'trash') {
          this.trashedEntries = await ipc.listArchivedOrTrashed('trashed');
        }
      }
      await this.refreshAllObjects();
    } catch (err) {
      appStore.showError(err);
    }
  }

  private applyCollectionFilter(items: ObjectCardDto[], ast: Record<string, unknown>): ObjectCardDto[] {
    return items.filter((obj) => {
      if (typeof ast.type === 'string' && obj.type !== ast.type) return false;
      if (typeof ast.minPriority === 'number' && obj.priority < ast.minPriority) return false;
      if (typeof ast.tagId === 'string' && !obj.tags.some((t) => t.id === ast.tagId)) return false;
      return true;
    });
  }

  private targetMatches(a: TabTarget, b: TabTarget): boolean {
    return JSON.stringify(a) === JSON.stringify(b);
  }

  async navigateTo(target: TabTarget, openInNewTab = false): Promise<void> {
    this.clearSelection();
    if (!openInNewTab) {
      const existing = this.tabs.find((t) => this.targetMatches(t.target, target));
      if (existing) {
        this.activeTabId = existing.id;
      } else {
        const current = this.activeTab;
        const meta = this.buildTabMeta(target);
        this.tabs = this.tabs.map((t) =>
          t.id === current.id ? { ...t, ...meta, target } : t,
        );
      }
    } else {
      const meta = this.buildTabMeta(target);
      const next: WorkspaceTab = { id: makeTabId(), ...meta, target };
      this.tabs = [...this.tabs, next];
      this.activeTabId = next.id;
    }

    // Push history
    const sliced = this.history.slice(0, this.historyIndex + 1);
    this.history = [...sliced, target];
    this.historyIndex = this.history.length - 1;
    await this.refreshActiveFeed();
  }

  async openNewTab(): Promise<void> {
    await this.navigateTo({ kind: 'tool', toolId: 'tasks' }, true);
  }

  async switchTab(tabId: string): Promise<void> {
    this.clearSelection();
    this.activeTabId = tabId;
    await this.refreshActiveFeed();
  }

  async closeTab(tabId: string): Promise<void> {
    if (this.tabs.length <= 1) return;
    const nextTabs = this.tabs.filter((t) => t.id !== tabId);
    this.tabs = nextTabs;
    if (this.activeTabId === tabId) {
      this.activeTabId = nextTabs[0].id;
      await this.refreshActiveFeed();
    }
  }

  reorderTabs(draggedId: string, targetId: string): void {
    if (draggedId === targetId) return;
    const next = [...this.tabs];
    const fromIdx = next.findIndex((t) => t.id === draggedId);
    const toIdx = next.findIndex((t) => t.id === targetId);
    if (fromIdx < 0 || toIdx < 0 || fromIdx === toIdx) return;
    const [moved] = next.splice(fromIdx, 1);
    next.splice(toIdx, 0, moved);
    this.tabs = next;
  }

  async goBack(): Promise<void> {
    if (!this.canGoBack) return;
    this.historyIndex -= 1;
    const target = this.history[this.historyIndex];
    const current = this.activeTab;
    const meta = this.buildTabMeta(target);
    this.tabs = this.tabs.map((t) => (t.id === current.id ? { ...t, ...meta, target } : t));
    await this.refreshActiveFeed();
  }

  async goForward(): Promise<void> {
    if (!this.canGoForward) return;
    this.historyIndex += 1;
    const target = this.history[this.historyIndex];
    const current = this.activeTab;
    const meta = this.buildTabMeta(target);
    this.tabs = this.tabs.map((t) => (t.id === current.id ? { ...t, ...meta, target } : t));
    await this.refreshActiveFeed();
  }

  private buildTabMeta(target: TabTarget): { title: string; icon: string | null; color: string | null } {
    if (target.kind === 'tool') {
      const cfg = this.getToolConfig(target.toolId);
      return {
        title: `tool.${target.toolId}`,
        icon: cfg.icon,
        color: cfg.color,
      };
    }
    if (target.kind === 'project') {
      const p = this.projects.find((pr) => pr.id === target.projectId);
      return {
        title: p?.title ?? 'Project',
        icon: p?.icon ?? 'folder',
        color: p?.color ?? '#FF7A00',
      };
    }
    if (target.kind === 'object_type') {
      return { title: `type.${target.objectType}`, icon: null, color: '#4B8BFF' };
    }
    if (target.kind === 'tag') {
      const tg = this.tags.find((x) => x.id === target.tagId);
      return { title: tg?.name ?? 'Tag', icon: tg?.icon ?? 'tag', color: tg?.color ?? '#A78BFA' };
    }
    const col = this.collections.find((x) => x.id === target.collectionId);
    return { title: col?.name ?? 'Collection', icon: col?.icon ?? 'bookmark', color: col?.color ?? '#38BDF8' };
  }

  // Selection helpers
  toggleSelect(id: string): void {
    if (this.selectedSet.has(id)) {
      this.selectedIds = this.selectedIds.filter((x) => x !== id);
    } else {
      this.selectedIds = [...this.selectedIds, id];
    }
  }

  selectAll(ids: string[]): void {
    this.selectedIds = [...new Set(ids)];
  }

  clearSelection(): void {
    this.selectedIds = [];
  }

  // Mutations
  async createObject(payload: CreateObjectPayload): Promise<ObjectCardDto | null> {
    try {
      const created = await ipc.createObject(payload);
      await Promise.all([this.refreshMeta(), this.refreshActiveFeed(), this.refreshAllObjects()]);
      this.scheduleServerSync();
      return created;
    } catch (err) {
      appStore.showError(err);
      return null;
    }
  }

  async updateObject(payload: UpdateObjectPayload): Promise<ObjectCardDto | null> {
    try {
      const updated = await ipc.updateObject(payload);
      await Promise.all([this.refreshMeta(), this.refreshActiveFeed(), this.refreshAllObjects()]);
      this.scheduleServerSync();
      return updated;
    } catch (err) {
      appStore.showError(err);
      return null;
    }
  }

  async setTaskStatus(objectId: string, status: TaskStatus): Promise<void> {
    try {
      await ipc.updateTaskStatus(objectId, status);
      await Promise.all([this.refreshMeta(), this.refreshActiveFeed(), this.refreshAllObjects()]);
      this.scheduleServerSync();
    } catch (err) {
      appStore.showError(err);
    }
  }

  async deleteObjectFromDevice(objectId: string): Promise<void> {
    await ipc.deleteObjectFromDevice(objectId);
    await Promise.all([this.refreshMeta(), this.refreshActiveFeed(), this.refreshAllObjects()]);
    this.scheduleServerSync(objectId);
  }

  async toggleHabitDay(objectId: string, dayIndex: number): Promise<void> {
    try {
      await ipc.toggleHabitDay(objectId, dayIndex);
      await this.refreshActiveFeed();
    } catch (err) {
      appStore.showError(err);
    }
  }

  async setProjectViewMode(projectId: string, mode: CardViewMode): Promise<void> {
    try {
      await ipc.updateProject({ id: projectId, cardViewMode: mode });
      await this.refreshMeta();
    } catch (err) {
      appStore.showError(err);
    }
  }

  async addToBuffer(objectIds: string[], operation: BufferOperation): Promise<void> {
    try {
      const srcProj = this.activeProject?.id ?? null;
      this.bufferItems = await ipc.addToBuffer(objectIds, srcProj, operation);
      this.clearSelection();
      await this.refreshActiveFeed();
    } catch (err) {
      appStore.showError(err);
    }
  }

  async pasteFromBuffer(bufferItemId: string, targetProjectId: string): Promise<void> {
    try {
      this.bufferItems = await ipc.pasteFromBuffer(bufferItemId, targetProjectId);
      await Promise.all([this.refreshMeta(), this.refreshActiveFeed()]);
    } catch (err) {
      appStore.showError(err);
    }
  }

  async linkObjectsToProject(objectIds: string[], targetProjectId: string): Promise<void> {
    try {
      for (const oid of objectIds) {
        await ipc.setObjectProject(oid, targetProjectId);
      }
      this.clearSelection();
      await Promise.all([this.refreshMeta(), this.refreshActiveFeed()]);
    } catch (err) {
      appStore.showError(err);
    }
  }

  async setObjectProject(objectId: string, projectId: string | null): Promise<void> {
    try {
      await ipc.setObjectProject(objectId, projectId);
      await Promise.all([this.refreshMeta(), this.refreshActiveFeed()]);
    } catch (err) {
      appStore.showError(err);
    }
  }

  async pinEntity(entityType: PinnedEntityType, entityId: string): Promise<void> {
    try {
      this.pinnedItems = await ipc.pinEntity(entityType, entityId);
      appStore.showToast(i18n.t('nav.pinned'));
    } catch (err) {
      appStore.showError(err);
    }
  }

  async unpinEntity(entityType: PinnedEntityType, entityId: string): Promise<void> {
    try {
      this.pinnedItems = await ipc.unpinEntity(entityType, entityId);
    } catch (err) {
      appStore.showError(err);
    }
  }

  async reorderPinned(orderedIds: string[]): Promise<void> {
    try {
      this.pinnedItems = await ipc.reorderPinned(orderedIds);
    } catch (err) {
      appStore.showError(err);
    }
  }

  async swapPinnedWithBottomBar(pinnedId: string, bottomSlotIndex: number): Promise<void> {
    try {
      const nav = await ipc.swapPinnedWithBottomBar(pinnedId, bottomSlotIndex);
      this.pinnedItems = nav.pinned;
      this.bottomBarItems = nav.bottomBar;
    } catch (err) {
      appStore.showError(err);
    }
  }

  async setBottomBarSlot(slotIndex: number, entityType: PinnedEntityType, entityId: string): Promise<void> {
    try {
      const nav = await ipc.setBottomBarSlot(slotIndex, entityType, entityId);
      this.pinnedItems = nav.pinned;
      this.bottomBarItems = nav.bottomBar;
    } catch (err) {
      appStore.showError(err);
    }
  }

  openObjectEditor(objectId: string): void {
    if (this.activeTaskEditorId && this.activeTaskEditorId !== objectId) {
      this.editorHistory = [...this.editorHistory, this.activeTaskEditorId];
    }
    this.activeTaskEditorId = objectId;
  }

  openTaskEditor(objectId: string): void {
    this.openObjectEditor(objectId);
  }

  closeTaskEditor(): void {
    if (this.editorHistory.length > 0) {
      const next = this.editorHistory[this.editorHistory.length - 1];
      this.editorHistory = this.editorHistory.slice(0, -1);
      this.activeTaskEditorId = next;
    } else {
      this.activeTaskEditorId = null;
    }
  }

  async createAndOpenObject(
    type: ObjectType,
    opts?: {
      relationMode?: 'parent' | 'child';
      anchorObjectId?: string | null;
      defaultToInbox?: boolean;
    },
  ): Promise<ObjectCardDto | null> {
    const useInbox = Boolean(opts?.anchorObjectId || opts?.defaultToInbox);
    const projectIds = !useInbox && this.activeProject ? [this.activeProject.id] : [];
    const created = await this.createObject({
      type,
      title: '',
      description: '',
      priority: 0,
      ...(type === 'task' ? { durationMin: 25, energyKind: 'neutral' as const } : {}),
      projectIds,
      parentObjectId: null,
      allowEmptyTitle: true,
    });
    if (created) {
      if (opts?.anchorObjectId) {
        if (opts.relationMode === 'parent') {
          await ipc.linkObjectRelation(created.id, opts.anchorObjectId);
        } else {
          await ipc.linkObjectRelation(opts.anchorObjectId, created.id);
        }
        await Promise.all([this.refreshMeta(), this.refreshActiveFeed()]);
      }
      this.openObjectEditor(created.id);
    }
    return created;
  }

  async createAndOpenTask(parentObjectId: string | null = null): Promise<ObjectCardDto | null> {
    return this.createAndOpenObject('task', {
      relationMode: 'child',
      anchorObjectId: parentObjectId,
    });
  }

  async resetDemo(): Promise<void> {
    try {
      await ipc.resetDemoSpace();
      await this.bootstrap();
      appStore.showToast(i18n.t('common.done'));
    } catch (err) {
      appStore.showError(err);
    }
  }
}

export const workspaceStore = new WorkspaceStore();
