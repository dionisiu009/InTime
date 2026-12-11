<script lang="ts">
  import { slide } from 'svelte/transition';
  import type { ObjectCardDto, ObjectType, ProjectDto } from '$lib/domain/types';
  import { flattenProjectTree } from '$lib/domain/projectTree';
  import { getPriorityTitleClass } from '$lib/domain/dateColors';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { getDefaultTypeColor, UI_ICONS } from '$lib/infrastructure/icons';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';

  interface Props {
    title: string;
    items: ObjectCardDto[];
    currentProjectId: string;
    prioritizeCurrentProject?: boolean;
    mentionCounts?: Record<string, number>;
    onOpenObject: (obj: ObjectCardDto) => void;
    onUnlink?: (obj: ObjectCardDto) => void;
  }

  let {
    title,
    items,
    currentProjectId,
    prioritizeCurrentProject = false,
    mentionCounts = {},
    onOpenObject,
    onUnlink,
  }: Props = $props();

  let expanded = $state(false);
  let activeTypeFilters = $state<Set<ObjectType>>(new Set());
  let collapsedProjects = $state<Set<string>>(new Set());

  function countByType(list: ObjectCardDto[]): Array<{ type: ObjectType; count: number }> {
    const map = new Map<ObjectType, number>();
    for (const item of list) {
      map.set(item.type, (map.get(item.type) ?? 0) + 1);
    }
    return [...map.entries()].map(([type, count]) => ({ type, count }));
  }

  const headerTypeCounts = $derived(countByType(items));

  const filteredItems = $derived(
    activeTypeFilters.size === 0
      ? items
      : items.filter((item) => activeTypeFilters.has(item.type)),
  );

  interface ProjectGroup {
    key: string;
    title: string;
    icon: string | null;
    color: string | null;
    isInbox: boolean;
    items: ObjectCardDto[];
    typeCounts: Array<{ type: ObjectType; count: number }>;
  }

  const groupedByProject = $derived.by((): ProjectGroup[] => {
    if (filteredItems.length === 0) return [];
    const byProject = new Map<string, ObjectCardDto[]>();
    for (const obj of filteredItems) {
      const pid = obj.projectId && obj.projectId.trim() ? obj.projectId : 'inbox';
      const arr = byProject.get(pid) ?? [];
      arr.push(obj);
      byProject.set(pid, arr);
    }

    const projectMap = new Map<string, ProjectDto>(
      workspaceStore.projects.map((p) => [p.id, p]),
    );
    const treeOrder = flattenProjectTree(workspaceStore.projects).map((n) => n.project.id);

    const orderedKeys: string[] = [];
    if (prioritizeCurrentProject && byProject.has(currentProjectId)) {
      orderedKeys.push(currentProjectId);
    }
    for (const pid of treeOrder) {
      if (!orderedKeys.includes(pid) && byProject.has(pid)) {
        orderedKeys.push(pid);
      }
    }
    for (const pid of byProject.keys()) {
      if (pid !== 'inbox' && !orderedKeys.includes(pid)) {
        orderedKeys.push(pid);
      }
    }
    if (byProject.has('inbox') && !orderedKeys.includes('inbox')) {
      orderedKeys.push('inbox');
    }

    return orderedKeys.map((pid) => {
      const list = byProject.get(pid) ?? [];
      const proj = projectMap.get(pid);
      const isInbox = pid === 'inbox' || !proj;
      return {
        key: pid,
        title: isInbox ? i18n.t('nav.inbox') : proj.title,
        icon: isInbox ? null : proj.icon,
        color: isInbox ? '#8E8E93' : proj.color,
        isInbox,
        items: list,
        typeCounts: countByType(list),
      };
    });
  });

  function handleHeaderTypeClick(type: ObjectType) {
    if (!expanded) {
      expanded = true;
      activeTypeFilters = new Set([type]);
      return;
    }
    const next = new Set(activeTypeFilters);
    if (next.has(type)) {
      next.delete(type);
    } else {
      next.add(type);
    }
    activeTypeFilters = next;
  }

  function toggleProjectCollapse(projectKey: string) {
    const next = new Set(collapsedProjects);
    if (next.has(projectKey)) {
      next.delete(projectKey);
    } else {
      next.add(projectKey);
    }
    collapsedProjects = next;
  }

  function formatObjTitle(obj: ObjectCardDto): { text: string; ext: string } {
    const raw = obj.title || i18n.t(`type.${obj.type}`);
    if (obj.type === 'file') {
      const ext = typeof obj.metadata?.ext === 'string' ? obj.metadata.ext : '';
      if (ext && !raw.endsWith(`.${ext}`)) {
        return { text: raw, ext: `.${ext}` };
      }
      const dot = raw.lastIndexOf('.');
      if (dot > 0) {
        return { text: raw.slice(0, dot), ext: raw.slice(dot) };
      }
    }
    return { text: raw, ext: '' };
  }
</script>

<section class="flex flex-col">
  <!-- Header Row: Title on Left (#FFFFFF when expanded, #9A9EA7 when collapsed); Type Icons + Total Count on Right -->
  <div class="flex items-center justify-between gap-2 py-1">
    <button
      type="button"
      onclick={() => (expanded = !expanded)}
      class="text-[13px] font-medium transition-colors text-left truncate {expanded
        ? 'text-[#FFFFFF]'
        : 'text-[#9A9EA7] hover:text-white/80'}"
    >
      {title}
    </button>

    <div class="flex items-center gap-2 shrink-0">
      {#if headerTypeCounts.length > 0}
        <div class="flex items-center gap-2">
          {#each headerTypeCounts as entry (entry.type)}
            {@const typeCol = getDefaultTypeColor(entry.type)}
            {@const isFilteredIn =
              expanded && (activeTypeFilters.size === 0 || activeTypeFilters.has(entry.type))}
            <button
              type="button"
              onclick={() => handleHeaderTypeClick(entry.type)}
              title={i18n.t(`type.${entry.type}`)}
              class="inline-flex items-center gap-0.5 transition-opacity {isFilteredIn
                ? 'opacity-100'
                : 'opacity-50 hover:opacity-80'}"
              style="color: {isFilteredIn ? typeCol : '#9A9EA7'};"
            >
              <AppIcon
                fallbackType={entry.type}
                size={13}
                color={isFilteredIn ? typeCol : '#9A9EA7'}
              />
              {#if entry.count >= 2}
                <span class="text-[11px] font-mono-num leading-none">{entry.count}</span>
              {/if}
            </button>
          {/each}
        </div>
      {/if}

      <span class="text-[12px] font-mono-num text-[#9A9EA7] min-w-[10px] text-right">
        {items.length}
      </span>
    </div>
  </div>

  <!-- Expanded Block with 1px fading gray horizontal divider -->
  {#if expanded && items.length > 0}
    <div transition:slide={{ duration: 160 }} class="flex flex-col gap-2">
      <div
        aria-hidden="true"
        class="h-px w-full bg-gradient-to-r from-transparent via-[#3A3A3C] to-transparent my-0.5"
      ></div>

      {#if groupedByProject.length === 0}
        <p class="text-[12px] text-[#9A9EA7] py-1">{i18n.t('common.empty')}</p>
      {:else}
        {#each groupedByProject as group (group.key)}
          {@const isProjOpen = !collapsedProjects.has(group.key)}
          {@const projColor = group.color ?? '#8E8E93'}
          <div class="flex flex-col gap-1.5">
            <!-- Project Group Row: NO background, NO border; color ONLY on project icon; neutral title -->
            <button
              type="button"
              onclick={() => toggleProjectCollapse(group.key)}
              class="w-full flex items-center justify-between gap-2 py-1 text-left transition-opacity"
            >
              <span class="flex items-center gap-2 min-w-0">
                {#if group.isInbox}
                  <UI_ICONS.Inbox size={14} class="text-[#8E8E93] shrink-0" />
                {:else}
                  <AppIcon name={group.icon ?? 'folder'} size={14} color={projColor} class="shrink-0" />
                {/if}
                <span
                  class="text-[13px] font-medium truncate transition-colors {isProjOpen
                    ? 'text-[#FFFFFF]'
                    : 'text-[#9A9EA7]'}"
                >
                  {group.title}
                </span>
              </span>

              <span class="flex items-center gap-2 shrink-0">
                {#each group.typeCounts as tc (tc.type)}
                  <span class="inline-flex items-center gap-0.5" style="color: {getDefaultTypeColor(tc.type)};">
                    <AppIcon fallbackType={tc.type} size={12.5} color={getDefaultTypeColor(tc.type)} />
                    {#if tc.count >= 2}
                      <span class="text-[11px] font-mono-num leading-none">{tc.count}</span>
                    {/if}
                  </span>
                {/each}
                <span class="text-[12px] font-mono-num text-[#9A9EA7] min-w-[10px] text-right">
                  {group.items.length}
                </span>
              </span>
            </button>

            {#if isProjOpen}
              <div class="flex flex-col gap-1.5">
                {#each group.items as obj (obj.id)}
                  {@const formatted = formatObjTitle(obj)}
                  {@const titleCol = getPriorityTitleClass(obj.priority)}
                  {@const borderCol =
                    obj.accentColor ?? (obj.priority > 0 ? undefined : undefined)}
                  <div
                    role="button"
                    tabindex="0"
                    onclick={() => onOpenObject(obj)}
                    onkeydown={(e) => e.key === 'Enter' && onOpenObject(obj)}
                    class="group w-full rounded-[11px] bg-[#121214] hover:bg-[#19191D] border border-[#2C2C30] px-3 py-2 flex items-center justify-between gap-2 text-left cursor-pointer transition-colors"
                    style={borderCol ? `border-color: color-mix(in srgb, ${borderCol} 45%, #2C2C30);` : undefined}
                  >
                    <span class="flex items-center gap-2 min-w-0 flex-1">
                      {#if obj.type === 'task'}
                        <span
                          class="h-4 w-4 rounded-[4px] border-[1.5px] flex items-center justify-center shrink-0"
                          style="border-color: {obj.accentColor ?? '#FF7A00'}; background-color: {obj.task?.status === 'done'
                            ? obj.accentColor ?? '#FF7A00'
                            : 'transparent'};"
                        >
                          {#if obj.task?.status === 'done'}
                            <UI_ICONS.Check size={10} class="text-black" strokeWidth={3} />
                          {/if}
                        </span>
                      {:else}
                        <AppIcon
                          name={obj.customIcon}
                          fallbackType={obj.type}
                          size={14}
                          color={obj.accentColor ?? getDefaultTypeColor(obj.type)}
                          class="shrink-0"
                        />
                      {/if}
                      <span class="text-[13px] font-medium truncate {titleCol}">
                        {formatted.text}{#if formatted.ext}<span class="text-[#8E8E93] font-normal">{formatted.ext}</span>{/if}
                      </span>
                    </span>

                    <span class="flex items-center gap-2 shrink-0">
                      {#if (mentionCounts[obj.id] ?? 0) > 0}
                        <span
                          class="inline-flex items-center gap-1 rounded-full px-1.5 py-0.5 text-[10.5px] font-mono-num bg-[var(--accent-tint)] text-[var(--accent)]"
                          title={i18n.t('editor.mentions_count', { count: mentionCounts[obj.id] })}
                        >
                          <UI_ICONS.Link2 size={10} />
                          <span>{mentionCounts[obj.id]}</span>
                        </span>
                      {/if}
                      {#if obj.type === 'file' && typeof obj.metadata?.sizeLabel === 'string'}
                        <span class="text-[11px] font-mono-num text-[#8E8E93]">
                          {obj.metadata.sizeLabel}
                        </span>
                      {:else if obj.progressPct !== null && obj.progressPct > 0}
                        <span class="text-[11px] font-mono-num text-[#8E8E93]">
                          {Math.round(obj.progressPct)}%
                        </span>
                      {/if}
                      {#if onUnlink}
                        <button
                          type="button"
                          aria-label={i18n.t('relations.unlink')}
                          title={i18n.t('relations.unlink')}
                          onclick={(e) => {
                            e.stopPropagation();
                            onUnlink(obj);
                          }}
                          class="opacity-0 group-hover:opacity-100 h-5 w-5 rounded-full flex items-center justify-center text-[#8E8E93] hover:text-[var(--status-error)] transition-opacity"
                        >
                          <UI_ICONS.X size={12} />
                        </button>
                      {/if}
                    </span>
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        {/each}
      {/if}
    </div>
  {/if}
</section>
