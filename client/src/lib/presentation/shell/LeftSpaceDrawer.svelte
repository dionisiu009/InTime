<script lang="ts">
  import type { ObjectType, PinnedEntityType, TabTarget } from '$lib/domain/types';
  import { flattenProjectTree } from '$lib/domain/projectTree';
  import { appStore } from '$lib/application/appStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { getDefaultTypeColor, UI_ICONS } from '$lib/infrastructure/icons';
  import { setCompactDragImage } from '$lib/infrastructure/dragGhost';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';

  const OBJECT_TYPES: ObjectType[] = [
    'task',
    'note',
    'habit',
    'person',
    'transaction',
    'file',
    'meeting',
    'voice_note',
    'link',
    'significant_date',
    'book',
    'secret',
  ];

  const TOOL_IDS = ['search', 'tasks', 'focus', 'budget', 'graph', 'tests', 'unread_comments', 'archive', 'trash'] as const;

  let openSections = $state({
    projects: true,
    objects: false,
    tools: true,
    collections: true,
    tags: true,
    help: false,
  });

  let dragOverProjectId = $state<string | null>(null);

  const projectTree = $derived(flattenProjectTree(workspaceStore.projects));

  function isTargetActive(target: TabTarget): boolean {
    return JSON.stringify(workspaceStore.activeTab?.target) === JSON.stringify(target);
  }

  function selectTarget(target: TabTarget, openInNewTab = false) {
    workspaceStore.navigateTo(target, openInNewTab);
    if (!appStore.isDesktop) {
      appStore.showSpaceDrawer = false;
    }
  }

  function startPinDrag(
    e: DragEvent,
    entityType: PinnedEntityType,
    entityId: string,
    label: string,
    color = '#FF7A00',
  ) {
    e.dataTransfer?.setData(
      'application/x-intime-pin',
      JSON.stringify({ entityType, entityId }),
    );
    setCompactDragImage(e, label, color);
  }

  async function handleDropOnProject(e: DragEvent, projectId: string) {
    e.preventDefault();
    dragOverProjectId = null;
    const bufferId = e.dataTransfer?.getData('application/x-intime-buffer');
    if (bufferId) {
      await workspaceStore.pasteFromBuffer(bufferId, projectId);
      return;
    }
    const objIdsJson = e.dataTransfer?.getData('application/x-intime-objects');
    if (objIdsJson) {
      try {
        const ids = JSON.parse(objIdsJson) as string[];
        if (ids.length > 0) {
          await workspaceStore.linkObjectsToProject(ids, projectId);
        }
      } catch {
        // ignore invalid payload
      }
    }
  }
</script>

<aside
  aria-label={i18n.t('nav.space')}
  class="{appStore.isDesktop
    ? 'w-[260px] border-r border-[var(--border-default)]'
    : 'w-full'} h-full bg-[var(--bg-base)] flex flex-col shrink-0 select-none"
>
  <!-- Top Space Switcher (no gray bottom border line) -->
  <div class="h-14 md:h-13 px-4 md:px-3 flex items-center justify-between shrink-0">
    <button
      type="button"
      onclick={() => (appStore.activeModal = { kind: 'settings' })}
      class="flex items-center gap-2.5 min-w-0 hover:opacity-85"
    >
      <span class="inline-flex h-8 w-8 md:h-7 md:w-7 items-center justify-center rounded-lg bg-[var(--cat-blue-tint)] text-[var(--cat-blue)] shrink-0">
        <UI_ICONS.Globe size={17} />
      </span>
      <span class="text-[16px] md:text-[14.5px] font-medium text-[var(--text-primary)] truncate">
        {appStore.settings.spaceName}
      </span>
    </button>

    <div class="flex items-center gap-1 shrink-0">
      <button
        type="button"
        onclick={() => (appStore.activeModal = { kind: 'settings' })}
        aria-label={i18n.t('nav.settings')}
        class="h-9 w-9 md:h-8 md:w-8 inline-flex items-center justify-center rounded-full text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--surface-card)] shrink-0"
      >
        <UI_ICONS.MoreVertical size={17} />
      </button>
      {#if !appStore.isDesktop}
        <button
          type="button"
          onclick={() => (appStore.showSpaceDrawer = false)}
          aria-label={i18n.t('common.close')}
          class="h-9 w-9 inline-flex items-center justify-center rounded-full text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--surface-card)] shrink-0"
        >
          <UI_ICONS.X size={18} />
        </button>
      {/if}
    </div>
  </div>

  <!-- Scrollable Capacities-style body (every entity is draggable to Pin!) -->
  <div class="flex-1 overflow-y-auto px-3.5 md:px-2.5 py-3 flex flex-col gap-3.5 md:gap-3">
    <!-- 1. Projects -->
    <section>
      <div class="flex items-center justify-between px-1.5 mb-1.5">
        <button
          type="button"
          onclick={() => (openSections.projects = !openSections.projects)}
          class="flex items-center gap-1 text-[12px] md:text-[11px] font-medium uppercase tracking-wider text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
        >
          {#if openSections.projects}
            <UI_ICONS.ChevronDown size={14} />
          {:else}
            <UI_ICONS.ChevronRight size={14} />
          {/if}
          <span>{i18n.t('nav.projects')}</span>
        </button>
        <button
          type="button"
          onclick={() => (appStore.activeModal = { kind: 'create_project', parentProjectId: null })}
          aria-label={i18n.t('nav.new_project')}
          class="text-[var(--text-secondary)] hover:text-[var(--accent)]"
        >
          <UI_ICONS.Plus size={16} />
        </button>
      </div>

      {#if openSections.projects}
        <ul class="flex flex-col gap-0.5">
          {#each projectTree as node (node.project.id)}
            {@const proj = node.project}
            {@const target = { kind: 'project', projectId: proj.id } as const}
            {@const active = isTargetActive(target)}
            <li>
              <button
                type="button"
                draggable="true"
                ondragstart={(e) => startPinDrag(e, 'project', proj.id, proj.title, proj.color ?? '#FF7A00')}
                onclick={(e) => selectTarget(target, e.ctrlKey || e.metaKey)}
                onauxclick={(e) => {
                  if (e.button === 1) {
                    e.preventDefault();
                    selectTarget(target, true);
                  }
                }}
                ondragover={(e) => {
                  e.preventDefault();
                  dragOverProjectId = proj.id;
                }}
                ondragleave={() => (dragOverProjectId = null)}
                ondrop={(e) => handleDropOnProject(e, proj.id)}
                style="padding-left: {10 + node.depth * 20}px;"
                class="w-full flex items-center justify-between gap-2 rounded-[10px] pr-2.5 py-2 md:py-1.5 text-left transition-colors {dragOverProjectId === proj.id
                  ? 'ring-1 ring-[var(--accent)] bg-[var(--accent-tint)]'
                  : active
                    ? 'bg-[var(--surface-card)] text-[var(--accent)]'
                    : 'text-[var(--text-primary)] hover:bg-[var(--surface-card)]/60'}"
              >
                <span class="flex items-center gap-2.5 min-w-0">
                  <span
                    class="inline-flex h-6 w-6 md:h-5 md:w-5 items-center justify-center rounded-[6px] shrink-0"
                    style="background-color: color-mix(in srgb, {proj.color ?? '#FF7A00'} 18%, #000); color: {proj.color ?? '#FF7A00'};"
                  >
                    <AppIcon name={proj.icon ?? 'folder'} size={14} />
                  </span>
                  <span class="{node.depth > 0 ? 'text-[14.5px] md:text-[13px]' : 'text-[15px] md:text-[13.5px]'} truncate">{proj.title}</span>
                </span>
                <span class="font-mono-num text-[12px] md:text-[11px] text-[var(--text-secondary)] shrink-0">{proj.itemCount}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <!-- 2. Objects (12 types) -->
    <section class="border-t border-[var(--border-default)] pt-2.5">
      <button
        type="button"
        onclick={() => (openSections.objects = !openSections.objects)}
        class="w-full flex items-center justify-between px-1.5 mb-1.5 text-[12px] md:text-[11px] font-medium uppercase tracking-wider text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
      >
        <span class="flex items-center gap-1">
          {#if openSections.objects}
            <UI_ICONS.ChevronDown size={14} />
          {:else}
            <UI_ICONS.ChevronRight size={14} />
          {/if}
          <span>{i18n.t('nav.objects')}</span>
        </span>
        <span class="font-mono-num">12</span>
      </button>

      {#if openSections.objects}
        <ul class="flex flex-col gap-0.5">
          {#each OBJECT_TYPES as ot}
            {@const target = { kind: 'object_type', objectType: ot } as const}
            {@const active = isTargetActive(target)}
            {@const col = getDefaultTypeColor(ot)}
            <li>
              <button
                type="button"
                draggable="true"
                ondragstart={(e) => startPinDrag(e, 'object_type', ot, i18n.t(`type.${ot}`), col)}
                onclick={(e) => selectTarget(target, e.ctrlKey || e.metaKey)}
                onauxclick={(e) => {
                  if (e.button === 1) {
                    e.preventDefault();
                    selectTarget(target, true);
                  }
                }}
                class="w-full flex items-center gap-2.5 rounded-[10px] px-2.5 py-2 md:py-1.5 text-left text-[15px] md:text-[13.5px] transition-colors {active
                  ? 'bg-[var(--surface-card)] text-[var(--accent)]'
                  : 'text-[var(--text-primary)] hover:bg-[var(--surface-card)]/60'}"
              >
                <span
                  class="inline-flex h-6 w-6 md:h-5 md:w-5 items-center justify-center rounded-[6px] shrink-0"
                  style="background-color: color-mix(in srgb, {col} 18%, #000); color: {col};"
                >
                  <AppIcon fallbackType={ot} size={14} />
                </span>
                <span class="truncate">{i18n.t(`type.${ot}`)}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <!-- 3. Tools -->
    <section class="border-t border-[var(--border-default)] pt-2.5">
      <button
        type="button"
        onclick={() => (openSections.tools = !openSections.tools)}
        class="w-full flex items-center gap-1 px-1.5 mb-1.5 text-[12px] md:text-[11px] font-medium uppercase tracking-wider text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
      >
        {#if openSections.tools}
          <UI_ICONS.ChevronDown size={14} />
        {:else}
          <UI_ICONS.ChevronRight size={14} />
        {/if}
        <span>{i18n.t('nav.tools')}</span>
      </button>

      {#if openSections.tools}
        <ul class="flex flex-col gap-0.5">
          {#each TOOL_IDS as toolId}
            {@const cfg = workspaceStore.getToolConfig(toolId)}
            {@const target = { kind: 'tool', toolId } as const}
            {@const active = isTargetActive(target)}
            <li>
              <button
                type="button"
                draggable="true"
                ondragstart={(e) => startPinDrag(e, 'tool', toolId, i18n.t(`tool.${toolId}`), cfg.color)}
                onclick={(e) => selectTarget(target, e.ctrlKey || e.metaKey)}
                onauxclick={(e) => {
                  if (e.button === 1) {
                    e.preventDefault();
                    selectTarget(target, true);
                  }
                }}
                class="w-full flex items-center gap-2.5 rounded-[10px] px-2.5 py-2 md:py-1.5 text-left text-[15px] md:text-[13.5px] transition-colors {active
                  ? 'bg-[var(--surface-card)] text-[var(--accent)]'
                  : toolId === 'trash'
                    ? 'text-[var(--status-error)] hover:bg-[var(--surface-card)]/60'
                    : 'text-[var(--text-primary)] hover:bg-[var(--surface-card)]/60'}"
              >
                <span
                  class="inline-flex h-6 w-6 md:h-5 md:w-5 items-center justify-center rounded-[6px] shrink-0"
                  style="background-color: color-mix(in srgb, {cfg.color} 18%, #000); color: {cfg.color};"
                >
                  <AppIcon name={cfg.icon} size={14} />
                </span>
                <span class="truncate">{i18n.t(`tool.${toolId}`)}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <!-- 4. Collections -->
    <section class="border-t border-[var(--border-default)] pt-2.5">
      <button
        type="button"
        onclick={() => (openSections.collections = !openSections.collections)}
        class="w-full flex items-center gap-1 px-1.5 mb-1.5 text-[12px] md:text-[11px] font-medium uppercase tracking-wider text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
      >
        {#if openSections.collections}
          <UI_ICONS.ChevronDown size={14} />
        {:else}
          <UI_ICONS.ChevronRight size={14} />
        {/if}
        <span>{i18n.t('nav.collections')}</span>
      </button>

      {#if openSections.collections}
        <ul class="flex flex-col gap-0.5">
          {#each workspaceStore.collections as col (col.id)}
            {@const target = { kind: 'collection', collectionId: col.id } as const}
            {@const active = isTargetActive(target)}
            <li>
              <button
                type="button"
                draggable="true"
                ondragstart={(e) => startPinDrag(e, 'collection', col.id, col.name, col.color ?? '#38BDF8')}
                onclick={(e) => selectTarget(target, e.ctrlKey || e.metaKey)}
                onauxclick={(e) => {
                  if (e.button === 1) {
                    e.preventDefault();
                    selectTarget(target, true);
                  }
                }}
                class="w-full flex items-center gap-2.5 rounded-[10px] px-2.5 py-2 md:py-1.5 text-left text-[15px] md:text-[13.5px] transition-colors {active
                  ? 'bg-[var(--surface-card)] text-[var(--accent)]'
                  : 'text-[var(--text-primary)] hover:bg-[var(--surface-card)]/60'}"
              >
                <span
                  class="inline-flex h-6 w-6 md:h-5 md:w-5 items-center justify-center rounded-[6px] shrink-0"
                  style="background-color: color-mix(in srgb, {col.color ?? '#38BDF8'} 18%, #000); color: {col.color ?? '#38BDF8'};"
                >
                  <AppIcon name={col.icon ?? 'bookmark'} size={14} />
                </span>
                <span class="truncate">{col.name}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <!-- 5. Tags (hierarchical) -->
    <section class="border-t border-[var(--border-default)] pt-2.5">
      <button
        type="button"
        onclick={() => (openSections.tags = !openSections.tags)}
        class="w-full flex items-center gap-1 px-1.5 mb-1.5 text-[12px] md:text-[11px] font-medium uppercase tracking-wider text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
      >
        {#if openSections.tags}
          <UI_ICONS.ChevronDown size={14} />
        {:else}
          <UI_ICONS.ChevronRight size={14} />
        {/if}
        <span>{i18n.t('nav.tags')}</span>
      </button>

      {#if openSections.tags}
        <ul class="flex flex-col gap-0.5">
          {#each workspaceStore.tags.filter((t) => !t.parentTagId) as tag (tag.id)}
            {@const target = { kind: 'tag', tagId: tag.id } as const}
            {@const active = isTargetActive(target)}
            <li>
              <button
                type="button"
                draggable="true"
                ondragstart={(e) => startPinDrag(e, 'tag', tag.id, `#${tag.name}`, tag.color ?? '#A78BFA')}
                onclick={(e) => selectTarget(target, e.ctrlKey || e.metaKey)}
                onauxclick={(e) => {
                  if (e.button === 1) {
                    e.preventDefault();
                    selectTarget(target, true);
                  }
                }}
                class="w-full flex items-center gap-2.5 rounded-[10px] px-2.5 py-2 md:py-1.5 text-left text-[15px] md:text-[13.5px] transition-colors {active
                  ? 'bg-[var(--surface-card)] text-[var(--accent)]'
                  : 'text-[var(--text-primary)] hover:bg-[var(--surface-card)]/60'}"
              >
                <span
                  class="inline-flex h-6 w-6 md:h-5 md:w-5 items-center justify-center rounded-[6px] shrink-0"
                  style="background-color: color-mix(in srgb, {tag.color ?? '#A78BFA'} 18%, #000); color: {tag.color ?? '#A78BFA'};"
                >
                  <AppIcon name={tag.icon ?? 'tag'} size={14} />
                </span>
                <span class="truncate">#{tag.name}</span>
              </button>
              {#each workspaceStore.tags.filter((ct) => ct.parentTagId === tag.id) as subtag (subtag.id)}
                {@const stTarget = { kind: 'tag', tagId: subtag.id } as const}
                {@const stActive = isTargetActive(stTarget)}
                <button
                  type="button"
                  draggable="true"
                  ondragstart={(e) => startPinDrag(e, 'tag', subtag.id, `#${subtag.name}`, subtag.color ?? '#FF7A00')}
                  onclick={(e) => selectTarget(stTarget, e.ctrlKey || e.metaKey)}
                  onauxclick={(e) => {
                    if (e.button === 1) {
                      e.preventDefault();
                      selectTarget(stTarget, true);
                    }
                  }}
                  class="w-full flex items-center gap-2 rounded-[10px] pl-8 pr-2.5 py-1.5 md:py-1 text-left text-[14px] md:text-[12.5px] transition-colors {stActive
                    ? 'bg-[var(--surface-card)] text-[var(--accent)]'
                    : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
                >
                  <AppIcon name={subtag.icon ?? 'tag'} size={13} color={subtag.color ?? '#FF7A00'} class="shrink-0" />
                  <span class="truncate">#{subtag.name}</span>
                </button>
              {/each}
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <!-- 6. Help & Resources -->
    <section class="border-t border-[var(--border-default)] pt-2.5">
      <button
        type="button"
        onclick={() => (openSections.help = !openSections.help)}
        class="w-full flex items-center gap-1 px-1.5 mb-1.5 text-[12px] md:text-[11px] font-medium uppercase tracking-wider text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
      >
        {#if openSections.help}
          <UI_ICONS.ChevronDown size={14} />
        {:else}
          <UI_ICONS.ChevronRight size={14} />
        {/if}
        <span>{i18n.t('nav.help')}</span>
      </button>

      {#if openSections.help}
        <ul class="flex flex-col gap-0.5 text-[14px] md:text-[12.5px] text-[var(--text-secondary)]">
          {#each ['first_steps', 'faq', 'whats_new', 'feedback'] as hk}
            <li>
              <button
                type="button"
                onclick={() => appStore.showToast(i18n.t(`nav.help.${hk}`))}
                class="w-full text-left px-2.5 py-1.5 rounded-[8px] hover:bg-[var(--surface-card)] hover:text-[var(--text-primary)] truncate"
              >
                {i18n.t(`nav.help.${hk}`)}
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <!-- 7. Profile bar at bottom of scrollable body -->
    <div class="mt-auto pt-3 border-t border-[var(--border-default)] flex items-center justify-between gap-2 px-1">
      <div class="flex items-center gap-2.5 min-w-0">
        <div class="h-9 w-9 md:h-8 md:w-8 rounded-full bg-[var(--accent-tint)] border border-[var(--accent)]/40 text-[var(--accent)] flex items-center justify-center text-xs font-semibold uppercase shrink-0">
          {appStore.settings.profileNickname.slice(0, 2)}
        </div>
        <span class="text-[14.5px] md:text-[13px] font-medium text-[var(--text-primary)] truncate">
          @{appStore.settings.profileNickname}
        </span>
      </div>
      <button
        type="button"
        onclick={() => (appStore.activeModal = { kind: 'settings' })}
        aria-label={i18n.t('nav.settings')}
        class="h-9 w-9 md:h-8 md:w-8 inline-flex items-center justify-center rounded-full text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--surface-card)] shrink-0"
      >
        <UI_ICONS.Settings size={17} />
      </button>
    </div>
  </div>
</aside>
