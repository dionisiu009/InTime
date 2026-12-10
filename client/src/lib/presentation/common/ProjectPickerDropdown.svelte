<script lang="ts">
  import type { ProjectDto } from '$lib/domain/types';
  import { flattenProjectTree } from '$lib/domain/projectTree';
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';

  interface Props {
    projects: ProjectDto[];
    selectedProjectId: string | null;
    onSelect: (projectId: string | null) => void;
    align?: 'left' | 'right';
    direction?: 'down' | 'up';
    triggerVariant?: 'pill' | 'field';
  }

  let {
    projects,
    selectedProjectId,
    onSelect,
    align = 'left',
    direction = 'down',
    triggerVariant = 'pill',
  }: Props = $props();

  let open = $state(false);

  const tree = $derived(flattenProjectTree(projects));
  const selectedProject = $derived(
    selectedProjectId ? (projects.find((p) => p.id === selectedProjectId) ?? null) : null,
  );

  function choose(projectId: string | null) {
    open = false;
    onSelect(projectId);
  }
</script>

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="fixed inset-0 z-30" onclick={() => (open = false)}></div>
{/if}

<div class="relative {triggerVariant === 'field' ? 'w-full' : 'min-w-0'}">
  <button
    type="button"
    onclick={() => (open = !open)}
    class={triggerVariant === 'pill'
      ? 'inline-flex items-center gap-2 rounded-full bg-[var(--surface-card)] border border-[var(--border-default)] px-3 py-1.5 text-[13.5px] font-medium text-[var(--text-primary)] hover:border-[var(--accent)] max-w-[220px] transition-colors'
      : 'w-full flex items-center justify-between gap-2 rounded-[10px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3 py-2 text-sm text-[var(--text-primary)] hover:border-[var(--accent)] transition-colors'}
  >
    <span class="flex items-center gap-2 min-w-0">
      {#if selectedProject}
        <AppIcon
          name={selectedProject.icon ?? 'folder'}
          size={14}
          color={selectedProject.color ?? '#FF7A00'}
        />
        <span class="truncate">{selectedProject.title}</span>
      {:else}
        <UI_ICONS.Inbox size={14} class="text-[var(--text-secondary)] shrink-0" />
        <span class="truncate">{i18n.t('nav.inbox')}</span>
      {/if}
    </span>
    <UI_ICONS.ChevronDown
      size={13}
      class="text-[var(--text-secondary)] shrink-0 transition-transform {open ? 'rotate-180' : ''}"
    />
  </button>

  {#if open}
    <div
      class="absolute {align === 'right' ? 'right-0' : 'left-0'} {direction === 'up'
        ? 'bottom-full mb-1.5 w-full min-w-[220px]'
        : triggerVariant === 'pill'
          ? 'top-11 w-64'
          : 'top-full mt-1.5 w-full min-w-[220px]'} z-50 rounded-[14px] bg-[var(--surface-popover)] border border-[var(--border-default)] shadow-xl p-1.5 flex flex-col gap-0.5 max-h-64 overflow-y-auto animate-modal-pop"
    >
      <!-- Top option: Inbox (Вхідні) -->
      <button
        type="button"
        onclick={() => choose(null)}
        class="w-full px-2.5 py-2 rounded-[9px] text-left text-[13px] flex items-center justify-between gap-2 transition-colors {selectedProjectId === null
          ? 'bg-[var(--accent-tint)]/60 text-[var(--accent)] font-medium'
          : 'text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)]'}"
      >
        <span class="flex items-center gap-2 min-w-0">
          <span class="inline-flex h-5 w-5 items-center justify-center rounded-[6px] bg-[var(--surface-card)] text-[var(--text-secondary)] shrink-0">
            <UI_ICONS.Inbox size={13} />
          </span>
          <span class="truncate">{i18n.t('nav.inbox')}</span>
        </span>
        {#if selectedProjectId === null}
          <UI_ICONS.Check size={14} class="text-[var(--accent)] shrink-0" />
        {/if}
      </button>

      {#if tree.length > 0}
        <div class="my-1 border-t border-[var(--border-default)]"></div>
        {#each tree as node (node.project.id)}
          {@const proj = node.project}
          {@const isSelected = selectedProjectId === proj.id}
          {@const projColor = proj.color ?? '#FF7A00'}
          <button
            type="button"
            onclick={() => choose(proj.id)}
            style="padding-left: {10 + node.depth * 18}px;"
            class="w-full pr-2.5 py-1.5 rounded-[9px] text-left text-[13px] flex items-center justify-between gap-2 transition-colors {isSelected
              ? 'bg-[var(--accent-tint)]/60 text-[var(--accent)] font-medium'
              : 'text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)]'}"
          >
            <span class="flex items-center gap-2 min-w-0">
              <span
                class="inline-flex h-5 w-5 items-center justify-center rounded-[6px] shrink-0"
                style="background-color: color-mix(in srgb, {projColor} 18%, #000); color: {projColor};"
              >
                <AppIcon name={proj.icon ?? 'folder'} size={13} />
              </span>
              <span class="truncate">{proj.title}</span>
            </span>
            {#if isSelected}
              <UI_ICONS.Check size={14} class="text-[var(--accent)] shrink-0" />
            {/if}
          </button>
        {/each}
      {/if}
    </div>
  {/if}
</div>
