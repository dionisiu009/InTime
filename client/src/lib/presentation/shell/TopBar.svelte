<script lang="ts">
  import { onDestroy } from 'svelte';
  import { flip } from 'svelte/animate';
  import type { CardViewMode } from '$lib/domain/types';
  import { appStore } from '$lib/application/appStore.svelte';
  import { graphSettingsStore } from '$lib/application/graphSettingsStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';

  let tabMenuOpen = $state(false);
  let actionMenuOpen = $state(false);

  const activeTab = $derived(workspaceStore.activeTab);
  const activeProject = $derived(workspaceStore.activeProject);
  const isGraphTool = $derived(
    activeTab.target.kind === 'tool' && activeTab.target.toolId === 'graph',
  );

  const projectBreadcrumbs = $derived.by(() => {
    if (!activeProject?.parentProjectId) return [];
    const chain = [];
    const visited = new Set<string>([activeProject.id]);
    let curParentId: string | null = activeProject.parentProjectId;
    while (curParentId && !visited.has(curParentId)) {
      visited.add(curParentId);
      const p = workspaceStore.projects.find((item) => item.id === curParentId);
      if (!p) break;
      chain.unshift(p);
      curParentId = p.parentProjectId;
    }
    return chain;
  });

  function handleTabTitleClick() {
    actionMenuOpen = false;
    tabMenuOpen = !tabMenuOpen;
  }

  function handleActionMenuClick() {
    tabMenuOpen = false;
    actionMenuOpen = !actionMenuOpen;
  }

  function closeAllMenus() {
    tabMenuOpen = false;
    actionMenuOpen = false;
  }

  async function setProjectView(mode: CardViewMode) {
    if (activeProject) {
      await workspaceStore.setProjectViewMode(activeProject.id, mode);
    } else {
      await appStore.setDefaultCardViewMode(mode);
    }
    actionMenuOpen = false;
  }

  function openPersonalize() {
    actionMenuOpen = false;
    if (activeProject) {
      appStore.activeModal = {
        kind: 'icon_picker',
        target: 'project',
        targetId: activeProject.id,
        currentIcon: activeProject.icon,
        currentColor: activeProject.color,
        currentTitle: activeProject.title,
      };
    }
  }

  async function togglePinActive() {
    actionMenuOpen = false;
    const t = activeTab.target;
    if (t.kind === 'project') {
      const pinned = workspaceStore.pinnedItems.some(
        (p) => p.entityType === 'project' && p.entityId === t.projectId,
      );
      if (pinned) await workspaceStore.unpinEntity('project', t.projectId);
      else await workspaceStore.pinEntity('project', t.projectId);
    } else if (t.kind === 'tool') {
      const pinned = workspaceStore.pinnedItems.some(
        (p) => p.entityType === 'tool' && p.entityId === t.toolId,
      );
      if (pinned) await workspaceStore.unpinEntity('tool', t.toolId);
      else await workspaceStore.pinEntity('tool', t.toolId);
    }
  }

  function handleBulkArchiveOrTrash(action: 'archive' | 'trash') {
    actionMenuOpen = false;
    appStore.activeModal = {
      kind: 'multi_project',
      action,
      objectIds: [...workspaceStore.selectedIds],
      defaultProjectId: activeProject?.id ?? null,
    };
  }

  // Desktop tab drag-to-reorder state
  let tabRowEl: HTMLDivElement | undefined = $state();
  let draggingTabId = $state<string | null>(null);
  let pendingTabId: string | null = null;
  let dragStartX = 0;
  let lastPointerX = 0;
  let suppressTabClick = false;

  function cleanupTabDragListeners() {
    if (typeof window === 'undefined') return;
    window.removeEventListener('pointermove', onTabPointerMove);
    window.removeEventListener('pointerup', onTabPointerUp);
    window.removeEventListener('pointercancel', onTabPointerUp);
  }

  function onTabPointerMove(e: PointerEvent) {
    if (!pendingTabId) return;
    const dx = e.clientX - lastPointerX;
    lastPointerX = e.clientX;

    if (!draggingTabId) {
      if (Math.abs(e.clientX - dragStartX) < 5) return;
      draggingTabId = pendingTabId;
      suppressTabClick = true;
      if (workspaceStore.activeTabId !== draggingTabId) {
        void workspaceStore.switchTab(draggingTabId);
      }
    }

    if (!tabRowEl || !draggingTabId) return;
    const currentIdx = workspaceStore.tabs.findIndex((t) => t.id === draggingTabId);
    if (currentIdx < 0) return;

    const children = tabRowEl.querySelectorAll<HTMLElement>('[data-tab-id]');
    for (const el of children) {
      const targetId = el.dataset.tabId;
      if (!targetId || targetId === draggingTabId) continue;
      const targetIdx = workspaceStore.tabs.findIndex((t) => t.id === targetId);
      if (targetIdx < 0) continue;

      const rect = el.getBoundingClientRect();
      const mid = rect.left + rect.width * 0.5;
      if (targetIdx > currentIdx && dx >= 0 && e.clientX >= mid) {
        workspaceStore.reorderTabs(draggingTabId, targetId);
        break;
      }
      if (targetIdx < currentIdx && dx <= 0 && e.clientX <= mid) {
        workspaceStore.reorderTabs(draggingTabId, targetId);
        break;
      }
    }
  }

  function onTabPointerUp() {
    cleanupTabDragListeners();
    pendingTabId = null;
    draggingTabId = null;
    if (suppressTabClick) {
      setTimeout(() => {
        suppressTabClick = false;
      }, 0);
    }
  }

  function startTabPointerDrag(e: PointerEvent, tabId: string) {
    if (e.button !== 0 || workspaceStore.tabs.length <= 1) return;
    cleanupTabDragListeners();
    pendingTabId = tabId;
    dragStartX = e.clientX;
    lastPointerX = e.clientX;
    suppressTabClick = false;
    window.addEventListener('pointermove', onTabPointerMove);
    window.addEventListener('pointerup', onTabPointerUp);
    window.addEventListener('pointercancel', onTabPointerUp);
  }

  onDestroy(() => {
    cleanupTabDragListeners();
  });
</script>

{#if tabMenuOpen || actionMenuOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="fixed inset-0 z-20" onclick={closeAllMenus}></div>
{/if}

<header class="relative z-30 px-3 bg-[var(--bg-base)] flex flex-col shrink-0 select-none">
  <div class="h-13 flex items-center justify-between gap-2">
    {#if appStore.isDesktop}
      {#if workspaceStore.isSelectionMode}
        <div class="flex items-center gap-2 min-w-0">
          <span class="font-headline text-[17px] font-semibold text-[var(--accent)] tabular-nums truncate">
            {i18n.t('common.selected_count', { count: workspaceStore.selectedIds.length })}
          </span>
          <button
            type="button"
            onclick={() => workspaceStore.clearSelection()}
            class="text-xs px-2 py-0.5 rounded-full bg-[var(--surface-card)] border border-[var(--border-default)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] shrink-0"
          >
            {i18n.t('common.clear_selection')}
          </button>
        </div>
      {:else}
        <div
          bind:this={tabRowEl}
          role="tablist"
          aria-label={i18n.t('nav.new_tab')}
          class="flex items-center gap-1.5 min-w-0 flex-1 overflow-x-auto no-scrollbar py-1 {draggingTabId ? 'cursor-grabbing' : ''}"
        >
          {#each workspaceStore.tabs as tab (tab.id)}
            {@const isActive = tab.id === workspaceStore.activeTabId}
            {@const isDragging = tab.id === draggingTabId}
            {@const tabIcon = workspaceStore.resolveTabIcon(tab)}
            {@const tabColor = workspaceStore.resolveTabColor(tab) ?? '#FF7A00'}
            {@const tabTitle = workspaceStore.resolveTabTitle(tab)}
            <div
              role="presentation"
              data-tab-id={tab.id}
              animate:flip={{ duration: 150 }}
              onpointerdown={(e) => startTabPointerDrag(e, tab.id)}
              class="group relative inline-flex items-center rounded-[12px] transition-colors shrink-0 border {isDragging
                ? 'z-10 scale-[1.03] bg-[var(--accent-tint)] border-[var(--accent)] text-[var(--accent)] cursor-grabbing'
                : isActive
                  ? 'bg-[var(--accent-tint)] border-[var(--accent)]/40 text-[var(--accent)]'
                  : 'border-transparent text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--surface-card)]/60'}"
            >
              <button
                role="tab"
                aria-selected={isActive}
                type="button"
                onclick={() => {
                  if (suppressTabClick) return;
                  workspaceStore.switchTab(tab.id);
                }}
                onauxclick={(e) => {
                  if (e.button === 1 && workspaceStore.tabs.length > 1) {
                    e.preventDefault();
                    workspaceStore.closeTab(tab.id);
                  }
                }}
                class="inline-flex items-center gap-2 py-1.5 pl-2.5 {workspaceStore.tabs.length > 1
                  ? 'pr-1.5'
                  : 'pr-3'} text-left min-w-0 {draggingTabId ? 'cursor-grabbing' : 'cursor-pointer'}"
              >
                {#if tabIcon}
                  <span
                    class="inline-flex h-5 w-5 items-center justify-center rounded-[6px] shrink-0"
                    style="background-color: color-mix(in srgb, {tabColor} 18%, #000); color: {tabColor};"
                  >
                    <AppIcon name={tabIcon} size={13} color={tabColor} />
                  </span>
                {/if}
                <span class="text-[13px] truncate max-w-[168px] {isActive ? 'font-medium' : ''}">
                  {tabTitle}
                </span>
              </button>
              {#if workspaceStore.tabs.length > 1}
                <button
                  type="button"
                  onpointerdown={(e) => e.stopPropagation()}
                  onclick={(e) => {
                    e.stopPropagation();
                    workspaceStore.closeTab(tab.id);
                  }}
                  aria-label={i18n.t('common.close')}
                  class="mr-1.5 h-4 w-4 inline-flex items-center justify-center rounded-full text-[11px] leading-none transition-opacity {isActive
                    ? 'opacity-70 hover:opacity-100 hover:bg-black/25'
                    : 'opacity-0 group-hover:opacity-75 hover:!opacity-100 hover:bg-white/10'}"
                >
                  ×
                </button>
              {/if}
            </div>
          {/each}

          <button
            type="button"
            onclick={() => workspaceStore.openNewTab()}
            aria-label={i18n.t('nav.new_tab')}
            title={i18n.t('nav.new_tab')}
            class="inline-flex h-8 w-8 items-center justify-center rounded-[12px] text-[var(--text-secondary)] hover:bg-[var(--surface-card)] hover:text-[var(--text-primary)] transition-colors shrink-0"
          >
            <UI_ICONS.Plus size={16} />
          </button>
        </div>
      {/if}
    {:else}
      <div class="flex items-center gap-2 min-w-0">
        <!-- Left Space / Tab icon button -->
        <button
          type="button"
          onclick={() => (appStore.showSpaceDrawer = !appStore.showSpaceDrawer)}
          aria-label={i18n.t('nav.space')}
          class="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-full hover:bg-[var(--surface-card)] transition-colors"
        >
          {#if workspaceStore.resolveTabIcon(activeTab)}
            <AppIcon
              name={workspaceStore.resolveTabIcon(activeTab)}
              size={18}
              color={workspaceStore.resolveTabColor(activeTab) ?? 'var(--accent)'}
            />
          {:else}
            <UI_ICONS.Menu size={20} class="text-[var(--text-primary)]" />
          {/if}
        </button>

        <!-- TabTitle directly on #000000 (no card bg/border) OR Selection count -->
        {#if workspaceStore.isSelectionMode}
          <div class="flex items-center gap-2 min-w-0">
            <span class="font-headline text-[17px] font-semibold text-[var(--accent)] tabular-nums truncate">
              {i18n.t('common.selected_count', { count: workspaceStore.selectedIds.length })}
            </span>
            <button
              type="button"
              onclick={() => workspaceStore.clearSelection()}
              class="text-xs px-2 py-0.5 rounded-full bg-[var(--surface-card)] border border-[var(--border-default)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] shrink-0"
            >
              {i18n.t('common.clear_selection')}
            </button>
          </div>
        {:else}
          <button
            type="button"
            onclick={handleTabTitleClick}
            class="inline-flex items-center gap-1.5 min-w-0 py-1 px-1 rounded-lg hover:opacity-85 transition-opacity"
          >
            <span class="font-headline text-[18px] font-semibold text-[var(--text-primary)] truncate">
              {workspaceStore.resolveTabTitle(activeTab)}
            </span>
            <UI_ICONS.ChevronDown size={15} class="text-[var(--text-secondary)] shrink-0" />
          </button>
        {/if}
      </div>
    {/if}

    <!-- Right Controls: Inbox toggle (always on mobile; on desktop when collapsed) + Overflow menu -->
    <div class="flex items-center gap-1 shrink-0">
      {#if !appStore.isDesktop || !appStore.showRightDrawer}
        <button
          type="button"
          onclick={() => (appStore.showRightDrawer = !appStore.showRightDrawer)}
          aria-label={i18n.t('nav.inbox')}
          class="inline-flex h-9 px-2.5 items-center gap-1.5 rounded-full text-xs font-medium border border-[var(--border-default)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--surface-card)] transition-colors"
        >
          <UI_ICONS.Inbox size={15} class={appStore.showRightDrawer ? 'text-[var(--accent)]' : ''} />
          <span class="hidden sm:inline">{i18n.t('nav.inbox')}</span>
          {#if workspaceStore.inboxObjects.length > 0}
            <span class="font-mono-num text-[11px] text-[var(--accent)]">
              {workspaceStore.inboxObjects.length}
            </span>
          {/if}
        </button>
      {/if}

      <button
        type="button"
        onclick={handleActionMenuClick}
        aria-label="Actions"
        class="inline-flex h-9 w-9 items-center justify-center rounded-full text-[var(--text-primary)] hover:bg-[var(--surface-card)] transition-colors"
      >
        <UI_ICONS.MoreVertical size={19} />
      </button>
    </div>
  </div>

  <!-- Desktop Breadcrumbs for nested child projects -->
  {#if appStore.isDesktop && !workspaceStore.isSelectionMode && activeProject && projectBreadcrumbs.length > 0}
    <nav aria-label="Breadcrumbs" class="flex items-center gap-1.5 px-1 pb-2 pt-0.5 text-xs overflow-x-auto no-scrollbar">
      {#each projectBreadcrumbs as crumb (crumb.id)}
        <button
          type="button"
          onclick={() => workspaceStore.navigateTo({ kind: 'project', projectId: crumb.id })}
          class="text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition-colors truncate shrink-0"
        >
          {crumb.title}
        </button>
        <UI_ICONS.ChevronRight size={13} class="text-[var(--text-secondary)] shrink-0" />
      {/each}
      <span class="font-medium text-[var(--accent)] truncate shrink-0">
        {activeProject.title}
      </span>
    </nav>
  {/if}

  <!-- TabTitle Popover anchored OVER the trigger (top-1.5, #202020) -->
  {#if tabMenuOpen}
    <div
      role="dialog"
      class="absolute left-12 top-1.5 z-40 w-64 rounded-[16px] bg-[var(--surface-popover)] border border-[var(--border-default)] p-1.5"
    >
      <ul class="flex flex-col gap-0.5 max-h-60 overflow-y-auto">
        {#each workspaceStore.tabs as tab (tab.id)}
          {@const isActive = tab.id === workspaceStore.activeTabId}
          <li class="flex items-center gap-1">
            <button
              type="button"
              onclick={() => {
                workspaceStore.switchTab(tab.id);
                tabMenuOpen = false;
              }}
              class="flex-1 flex items-center gap-2 rounded-[10px] px-3 py-2 text-left text-sm min-w-0 transition-colors {isActive
                ? 'bg-[var(--accent-tint)] text-[var(--accent)] font-medium'
                : 'text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)]'}"
            >
              <AppIcon
                name={workspaceStore.resolveTabIcon(tab)}
                size={16}
                color={isActive ? 'var(--accent)' : workspaceStore.resolveTabColor(tab)}
                class="shrink-0"
              />
              <span class="truncate">{workspaceStore.resolveTabTitle(tab)}</span>
            </button>
            {#if workspaceStore.tabs.length > 1}
              <button
                type="button"
                onclick={() => workspaceStore.closeTab(tab.id)}
                class="px-2 py-1 text-xs text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                aria-label={i18n.t('common.close')}
              >
                ×
              </button>
            {/if}
          </li>
        {/each}
      </ul>

      <div class="my-1.5 border-t border-[var(--border-default)]"></div>

      <button
        type="button"
        onclick={() => {
          workspaceStore.openNewTab();
          tabMenuOpen = false;
        }}
        class="w-full flex items-center gap-2 rounded-[10px] px-3 py-2 text-sm text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)]"
      >
        <UI_ICONS.Plus size={16} class="text-[var(--accent)] shrink-0" />
        <span class="truncate">{i18n.t('nav.new_tab')}</span>
      </button>

      <div class="mt-1.5 border-t border-[var(--border-default)] pt-1.5 grid grid-cols-3 gap-1">
        <button
          type="button"
          disabled={!workspaceStore.canGoBack}
          onclick={() => {
            workspaceStore.goBack();
            tabMenuOpen = false;
          }}
          aria-label="Back"
          class="flex items-center justify-center rounded-[10px] py-2 text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)] disabled:opacity-30"
        >
          <UI_ICONS.ArrowLeft size={16} />
        </button>
        <button
          type="button"
          onclick={() => {
            workspaceStore.refreshActiveFeed();
            workspaceStore.refreshMeta();
            tabMenuOpen = false;
          }}
          aria-label="Refresh"
          class="flex items-center justify-center rounded-[10px] py-2 text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)]"
        >
          <UI_ICONS.RefreshCw size={15} />
        </button>
        <button
          type="button"
          disabled={!workspaceStore.canGoForward}
          onclick={() => {
            workspaceStore.goForward();
            tabMenuOpen = false;
          }}
          aria-label="Forward"
          class="flex items-center justify-center rounded-[10px] py-2 text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)] disabled:opacity-30"
        >
          <UI_ICONS.ArrowRight size={16} />
        </button>
      </div>
    </div>
  {/if}

  <!-- Context Action Popover (⋮) -->
  {#if actionMenuOpen}
    <div
      role="dialog"
      class="absolute right-3 top-11 z-40 rounded-[16px] bg-[var(--surface-popover)] border border-[var(--border-default)] p-2 text-sm max-h-[80vh] overflow-y-auto {isGraphTool && !workspaceStore.isSelectionMode
        ? 'w-72 sm:w-80'
        : 'w-60 p-1.5'}"
    >
      {#if workspaceStore.isSelectionMode}
        <button
          type="button"
          onclick={() => {
            workspaceStore.addToBuffer(workspaceStore.selectedIds, 'cut');
            actionMenuOpen = false;
          }}
          class="w-full flex items-center gap-2.5 rounded-[10px] px-3 py-2 text-left text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)]"
        >
          <UI_ICONS.Scissors size={15} class="text-[var(--text-secondary)] shrink-0" />
          <span class="truncate">{i18n.t('object.cut_to_buffer')}</span>
        </button>
        <button
          type="button"
          onclick={() => {
            workspaceStore.addToBuffer(workspaceStore.selectedIds, 'copy');
            actionMenuOpen = false;
          }}
          class="w-full flex items-center gap-2.5 rounded-[10px] px-3 py-2 text-left text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)]"
        >
          <UI_ICONS.Copy size={15} class="text-[var(--text-secondary)] shrink-0" />
          <span class="truncate">{i18n.t('object.copy_to_buffer')}</span>
        </button>
        <button
          type="button"
          onclick={() => {
            actionMenuOpen = false;
            appStore.activeModal = {
              kind: 'create_project',
              parentProjectId: activeProject?.id ?? null,
              fromSelection: true,
            };
          }}
          class="w-full flex items-center gap-2.5 rounded-[10px] px-3 py-2 text-left text-[var(--accent)] hover:bg-[var(--surface-popover-alt)]"
        >
          <UI_ICONS.FolderPlus size={15} class="shrink-0" />
          <span class="truncate">{i18n.t('nav.new_subproject')}</span>
        </button>
        <div class="my-1 border-t border-[var(--border-default)]"></div>
        <button
          type="button"
          onclick={() => handleBulkArchiveOrTrash('archive')}
          class="w-full flex items-center gap-2.5 rounded-[10px] px-3 py-2 text-left text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)]"
        >
          <UI_ICONS.Archive size={15} class="text-[var(--text-secondary)] shrink-0" />
          <span class="truncate">{i18n.t('object.archive_action')}</span>
        </button>
        <button
          type="button"
          onclick={() => handleBulkArchiveOrTrash('trash')}
          class="w-full flex items-center gap-2.5 rounded-[10px] px-3 py-2 text-left text-[var(--status-error)] hover:bg-[var(--surface-popover-alt)]"
        >
          <UI_ICONS.Trash2 size={15} class="shrink-0" />
          <span class="truncate">{i18n.t('object.trash_action')}</span>
        </button>
      {:else if isGraphTool}
        <div class="flex items-center justify-between px-2 py-1 mb-1">
          <span class="text-xs font-semibold text-[var(--text-primary)]">{i18n.t('graph.settings_title')}</span>
          <button
            type="button"
            onclick={() => graphSettingsStore.resetDefaults()}
            class="text-[11px] text-[var(--accent)] hover:underline"
          >
            {i18n.t('graph.reset_defaults')}
          </button>
        </div>

        <div class="relative mb-2">
          <UI_ICONS.Search size={13} class="absolute left-2.5 top-1/2 -translate-y-1/2 text-[var(--text-secondary)] pointer-events-none" />
          <input
            type="text"
            bind:value={graphSettingsStore.searchQuery}
            placeholder={i18n.t('graph.search_placeholder')}
            class="w-full rounded-[10px] bg-[#141414] border border-[var(--border-default)] pl-8 pr-7 py-1.5 text-xs text-[var(--text-primary)] placeholder:text-[var(--text-secondary)] focus:outline-none focus:border-[var(--accent)]"
          />
          {#if graphSettingsStore.searchQuery}
            <button
              type="button"
              onclick={() => (graphSettingsStore.searchQuery = '')}
              class="absolute right-2 top-1/2 -translate-y-1/2 text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              aria-label={i18n.t('common.clear')}
            >
              <UI_ICONS.X size={12} />
            </button>
          {/if}
        </div>

        <div class="px-1.5 pt-1 pb-1 text-[10px] font-medium uppercase tracking-wider text-[var(--text-secondary)]">
          {i18n.t('graph.filters')}
        </div>
        <div class="flex flex-col gap-0.5 mb-2">
          {#each [
            ['showLabels', 'graph.show_labels'],
            ['showProjectLinks', 'graph.show_project_links'],
            ['showObjectLinks', 'graph.show_object_links'],
            ['showSubprojectLinks', 'graph.show_subproject_links'],
            ['showSemanticLinks', 'graph.show_semantic_links'],
            ['hoverLensMode', 'graph.hover_lens'],
            ['showClusterAuras', 'graph.cluster_auras'],
            ['goalGravityMode', 'graph.goal_gravity'],
            ['showInbox', 'graph.show_inbox'],
            ['showCompleted', 'graph.show_completed'],
          ] as const as [prop, labelKey]}
            {@const enabled = graphSettingsStore[prop]}
            <button
              type="button"
              onclick={() => {
                graphSettingsStore[prop] = !enabled;
                graphSettingsStore.save();
              }}
              class="w-full flex items-center justify-between rounded-[9px] px-2 py-1.5 text-left text-xs text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)] transition-colors"
            >
              <span class="truncate">{i18n.t(labelKey)}</span>
              <span
                class="inline-flex h-4 w-7 items-center rounded-full p-0.5 transition-colors shrink-0 {enabled
                  ? 'bg-[var(--accent)] justify-end'
                  : 'bg-[#333333] justify-start'}"
              >
                <span class="h-3 w-3 rounded-full bg-white"></span>
              </span>
            </button>
          {/each}
        </div>

        <div class="my-1.5 border-t border-[var(--border-default)]"></div>

        <div class="px-1.5 pt-0.5 pb-1 text-[10px] font-medium uppercase tracking-wider text-[var(--text-secondary)]">
          {i18n.t('graph.typography_style')}
        </div>
        <div class="px-2 flex flex-col gap-2 mb-2 text-xs">
          <label class="flex flex-col gap-1">
            <div class="flex justify-between text-[11px]">
              <span class="text-[var(--text-secondary)]">{i18n.t('graph.node_size')}</span>
              <span class="font-mono-num text-[var(--text-primary)]">{graphSettingsStore.nodeSize.toFixed(1)}</span>
            </div>
            <input
              type="range"
              min="3"
              max="10"
              step="0.5"
              bind:value={graphSettingsStore.nodeSize}
              oninput={() => graphSettingsStore.save()}
              class="w-full accent-[var(--accent)] h-1"
            />
          </label>
          <label class="flex flex-col gap-1">
            <div class="flex justify-between text-[11px]">
              <span class="text-[var(--text-secondary)]">{i18n.t('graph.font_size')}</span>
              <span class="font-mono-num text-[var(--text-primary)]">{graphSettingsStore.fontSize}px</span>
            </div>
            <input
              type="range"
              min="9"
              max="18"
              step="1"
              bind:value={graphSettingsStore.fontSize}
              oninput={() => graphSettingsStore.save()}
              class="w-full accent-[var(--accent)] h-1"
            />
          </label>
          <label class="flex flex-col gap-1">
            <div class="flex justify-between text-[11px]">
              <span class="text-[var(--text-secondary)]">{i18n.t('graph.label_fade')}</span>
              <span class="font-mono-num text-[var(--text-primary)]">{graphSettingsStore.labelFadeThreshold.toFixed(2)}×</span>
            </div>
            <input
              type="range"
              min="0.25"
              max="1.8"
              step="0.05"
              bind:value={graphSettingsStore.labelFadeThreshold}
              oninput={() => graphSettingsStore.save()}
              class="w-full accent-[var(--accent)] h-1"
            />
          </label>
          <label class="flex flex-col gap-1">
            <div class="flex justify-between text-[11px]">
              <span class="text-[var(--text-secondary)]">{i18n.t('graph.edge_opacity')}</span>
              <span class="font-mono-num text-[var(--text-primary)]">{Math.round(graphSettingsStore.edgeOpacity * 100)}%</span>
            </div>
            <input
              type="range"
              min="0.1"
              max="0.85"
              step="0.02"
              bind:value={graphSettingsStore.edgeOpacity}
              oninput={() => graphSettingsStore.save()}
              class="w-full accent-[var(--accent)] h-1"
            />
          </label>
        </div>

        <div class="my-1.5 border-t border-[var(--border-default)]"></div>

        <div class="px-1.5 pt-0.5 pb-1 text-[10px] font-medium uppercase tracking-wider text-[var(--text-secondary)]">
          {i18n.t('graph.forces')}
        </div>
        <div class="px-2 flex flex-col gap-2 mb-2.5 text-xs">
          <label class="flex flex-col gap-1">
            <div class="flex justify-between text-[11px]">
              <span class="text-[var(--text-secondary)]">{i18n.t('graph.repulsion')}</span>
              <span class="font-mono-num text-[var(--text-primary)]">{graphSettingsStore.repulsion}</span>
            </div>
            <input
              type="range"
              min="100"
              max="900"
              step="20"
              bind:value={graphSettingsStore.repulsion}
              oninput={() => graphSettingsStore.save()}
              class="w-full accent-[var(--accent)] h-1"
            />
          </label>
          <label class="flex flex-col gap-1">
            <div class="flex justify-between text-[11px]">
              <span class="text-[var(--text-secondary)]">{i18n.t('graph.link_distance')}</span>
              <span class="font-mono-num text-[var(--text-primary)]">{graphSettingsStore.linkDistance}</span>
            </div>
            <input
              type="range"
              min="45"
              max="180"
              step="5"
              bind:value={graphSettingsStore.linkDistance}
              oninput={() => graphSettingsStore.save()}
              class="w-full accent-[var(--accent)] h-1"
            />
          </label>
          <label class="flex flex-col gap-1">
            <div class="flex justify-between text-[11px]">
              <span class="text-[var(--text-secondary)]">{i18n.t('graph.center_gravity')}</span>
              <span class="font-mono-num text-[var(--text-primary)]">{graphSettingsStore.centerGravity.toFixed(3)}</span>
            </div>
            <input
              type="range"
              min="0.01"
              max="0.15"
              step="0.005"
              bind:value={graphSettingsStore.centerGravity}
              oninput={() => graphSettingsStore.save()}
              class="w-full accent-[var(--accent)] h-1"
            />
          </label>
        </div>

        <div class="grid grid-cols-2 gap-1.5 px-1 mb-2">
          <button
            type="button"
            onclick={() => {
              graphSettingsStore.requestFitView();
              actionMenuOpen = false;
            }}
            class="flex items-center justify-center gap-1.5 rounded-[10px] bg-[#161616] border border-[var(--border-default)] py-1.5 px-2 text-xs text-[var(--text-primary)] hover:border-[var(--accent)] transition-colors"
          >
            <UI_ICONS.Maximize2 size={13} class="text-[var(--accent)] shrink-0" />
            <span class="truncate">{i18n.t('graph.fit_view')}</span>
          </button>
          <button
            type="button"
            onclick={() => graphSettingsStore.requestRestart()}
            class="flex items-center justify-center gap-1.5 rounded-[10px] bg-[#161616] border border-[var(--border-default)] py-1.5 px-2 text-xs text-[var(--text-primary)] hover:border-[var(--accent)] transition-colors"
          >
            <UI_ICONS.RotateCw size={13} class="text-[var(--accent)] shrink-0" />
            <span class="truncate">{i18n.t('graph.restart_layout')}</span>
          </button>
        </div>

        <div class="my-1 border-t border-[var(--border-default)]"></div>

        <button
          type="button"
          onclick={togglePinActive}
          class="w-full flex items-center gap-2.5 rounded-[10px] px-2.5 py-1.5 text-left text-xs text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)]"
        >
          <UI_ICONS.Pin size={14} class="text-[var(--accent)] shrink-0" />
          <span class="truncate">{i18n.t('nav.pin')}</span>
        </button>
        <button
          type="button"
          onclick={() => {
            actionMenuOpen = false;
            appStore.activeModal = { kind: 'settings' };
          }}
          class="w-full flex items-center gap-2.5 rounded-[10px] px-2.5 py-1.5 text-left text-xs text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)]"
        >
          <UI_ICONS.Settings size={14} class="text-[var(--text-secondary)] shrink-0" />
          <span class="truncate">{i18n.t('nav.settings')}</span>
        </button>
      {:else}
        <div class="px-3 py-1.5 text-[11px] font-medium text-[var(--text-secondary)] uppercase tracking-wider">
          {i18n.t('nav.view_mode')}
        </div>
        {#each (['compact', 'medium', 'large'] as const) as mode}
          {@const currentMode = activeProject?.cardViewMode ?? appStore.settings.defaultCardViewMode}
          <button
            type="button"
            onclick={() => setProjectView(mode)}
            class="w-full flex items-center justify-between rounded-[10px] px-3 py-1.5 text-left {currentMode === mode
              ? 'text-[var(--accent)] bg-[var(--accent-tint)]'
              : 'text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)]'}"
          >
            <span class="truncate">{i18n.t(`nav.view_${mode}`)}</span>
            {#if currentMode === mode}
              <UI_ICONS.Check size={14} class="shrink-0" />
            {/if}
          </button>
        {/each}

        <div class="my-1.5 border-t border-[var(--border-default)]"></div>

        {#if activeProject}
          <button
            type="button"
            onclick={openPersonalize}
            class="w-full flex items-center gap-2.5 rounded-[10px] px-3 py-2 text-left text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)]"
          >
            <UI_ICONS.Pencil size={15} class="text-[var(--text-secondary)] shrink-0" />
            <span class="truncate">{i18n.t('nav.personalize')}</span>
          </button>
          <button
            type="button"
            onclick={() => {
              actionMenuOpen = false;
              appStore.activeModal = { kind: 'project_schedule', projectId: activeProject.id };
            }}
            class="w-full flex items-center gap-2.5 rounded-[10px] px-3 py-2 text-left text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)]"
          >
            <UI_ICONS.Calendar size={15} class="text-[var(--accent)] shrink-0" />
            <span class="truncate">{i18n.t('project_schedule.menu_item')}</span>
          </button>
        {/if}

        {#if activeTab.target.kind === 'project' || activeTab.target.kind === 'tool'}
          <button
            type="button"
            onclick={togglePinActive}
            class="w-full flex items-center gap-2.5 rounded-[10px] px-3 py-2 text-left text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)]"
          >
            <UI_ICONS.Pin size={15} class="text-[var(--accent)] shrink-0" />
            <span class="truncate">{i18n.t('nav.pin')}</span>
          </button>
        {/if}

        <div class="my-1.5 border-t border-[var(--border-default)]"></div>

        <button
          type="button"
          onclick={() => {
            actionMenuOpen = false;
            appStore.activeModal = { kind: 'biorhythms' };
          }}
          class="w-full flex items-center gap-2.5 rounded-[10px] px-3 py-2 text-left text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)]"
        >
          <UI_ICONS.Moon size={15} class="text-[var(--accent)] shrink-0" />
          <span class="truncate">{i18n.t('biorhythms.title')}</span>
        </button>

        <button
          type="button"
          onclick={() => {
            actionMenuOpen = false;
            appStore.activeModal = { kind: 'settings' };
          }}
          class="w-full flex items-center gap-2.5 rounded-[10px] px-3 py-2 text-left text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)]"
        >
          <UI_ICONS.Settings size={15} class="text-[var(--text-secondary)] shrink-0" />
          <span class="truncate">{i18n.t('nav.settings')}</span>
        </button>
      {/if}
    </div>
  {/if}
</header>
