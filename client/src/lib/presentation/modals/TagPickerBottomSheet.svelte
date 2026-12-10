<script lang="ts">
  import { untrack } from 'svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { appStore } from '$lib/application/appStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { ipc } from '$lib/infrastructure/ipc';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';
  import ConfirmClearModal from './ConfirmClearModal.svelte';

  interface Props {
    initialSelectedIds: string[];
    onChange?: (tagIds: string[]) => void;
    onApply: (tagIds: string[]) => void;
    onClose: () => void;
  }

  let { initialSelectedIds, onChange, onApply, onClose }: Props = $props();

  let selectedIds = $state<string[]>(untrack(() => [...initialSelectedIds]));
  let query = $state('');
  let showConfirmClear = $state(false);
  let creating = $state(false);

  const selectedSet = $derived(new Set(selectedIds));
  const normalizedQuery = $derived(query.trim().toLowerCase());

  const rootTags = $derived(
    workspaceStore.tags.filter((t) => {
      if (t.parentTagId) return false;
      if (!normalizedQuery) return true;
      const childrenMatch = workspaceStore.tags.some(
        (c) => c.parentTagId === t.id && c.name.toLowerCase().includes(normalizedQuery),
      );
      return t.name.toLowerCase().includes(normalizedQuery) || childrenMatch;
    }),
  );

  function childTags(parentId: string) {
    return workspaceStore.tags.filter(
      (c) =>
        c.parentTagId === parentId &&
        (!normalizedQuery || c.name.toLowerCase().includes(normalizedQuery)),
    );
  }

  const exactMatchExists = $derived(
    normalizedQuery.length === 0 ||
      workspaceStore.tags.some((t) => t.name.toLowerCase() === normalizedQuery),
  );

  function toggleTag(id: string) {
    if (selectedSet.has(id)) {
      selectedIds = selectedIds.filter((x) => x !== id);
    } else {
      selectedIds = [...selectedIds, id];
    }
    onChange?.(selectedIds);
  }

  async function quickCreateTag() {
    const clean = query.trim().replace(/^#/, '');
    if (!clean || creating) return;
    creating = true;
    try {
      const created = await ipc.createTag({
        name: clean,
        icon: 'tag',
        color: '#A78BFA',
      });
      await workspaceStore.refreshMeta();
      selectedIds = [...selectedIds, created.id];
      query = '';
      onChange?.(selectedIds);
    } catch (err) {
      appStore.showError(err);
    } finally {
      creating = false;
    }
  }
</script>

<!-- Backdrop + Bottom Sheet (.animate-sheet-up) -->
<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="fixed inset-0 z-[70] bg-black/70 flex justify-center {appStore.isDesktop ? 'items-center p-4' : 'items-end'}"
  onclick={() => onApply(selectedIds)}
>
  <div
    class="w-full {appStore.isDesktop
      ? 'max-w-md rounded-[20px] border animate-modal-pop'
      : 'max-w-lg rounded-t-[22px] border-t border-x animate-sheet-up'} bg-[#141414] border-[var(--border-default)] p-4 pb-5 max-h-[82vh] flex flex-col gap-3 shadow-2xl"
    onclick={(e) => e.stopPropagation()}
  >
    {#if !appStore.isDesktop}
      <div class="mx-auto h-1 w-10 rounded-full bg-[var(--border-default)]"></div>
    {/if}

    <!-- Header -->
    <div class="flex items-center justify-between">
      <button
        type="button"
        onclick={onClose}
        aria-label={i18n.t('common.cancel')}
        class="h-8 w-8 rounded-full text-[var(--text-secondary)] hover:text-white inline-flex items-center justify-center"
      >
        <UI_ICONS.X size={18} />
      </button>
      <div class="flex items-center gap-2 font-headline text-[15.5px] font-semibold text-[var(--text-primary)]">
        <UI_ICONS.Tag size={16} class="text-[var(--accent)]" />
        <span>{i18n.t('tag_sheet.title')}</span>
      </div>
      <button
        type="button"
        onclick={() => onApply(selectedIds)}
        aria-label={i18n.t('common.done')}
        class="h-8 w-8 rounded-full text-[var(--accent)] hover:bg-[var(--accent-tint)] inline-flex items-center justify-center"
      >
        <UI_ICONS.Check size={19} />
      </button>
    </div>

    <!-- Search Input -->
    <div class="relative">
      <input
        type="text"
        bind:value={query}
        placeholder={i18n.t('tag_sheet.search_placeholder')}
        class="w-full rounded-[12px] bg-[#1C1C1C] border border-[var(--border-default)] px-3.5 py-2.5 text-[14px] text-[var(--text-primary)] placeholder:text-[var(--text-secondary)] focus:outline-none focus:border-[var(--accent)]"
      />
    </div>

    {#if !exactMatchExists}
      <button
        type="button"
        onclick={quickCreateTag}
        disabled={creating}
        class="w-full flex items-center gap-2 rounded-[10px] px-3 py-2 text-[13.5px] text-[var(--accent)] bg-[var(--accent-tint)] hover:brightness-110"
      >
        <UI_ICONS.Plus size={15} />
        <span>{i18n.t('tag_sheet.create', { name: query.trim() })}</span>
      </button>
    {/if}

    <!-- Tag Checklist -->
    <div class="flex-1 overflow-y-auto flex flex-col gap-1 pr-0.5">
      {#each rootTags as tag (tag.id)}
        {@const checked = selectedSet.has(tag.id)}
        {@const col = tag.color ?? '#A78BFA'}
        <button
          type="button"
          onclick={() => toggleTag(tag.id)}
          class="w-full flex items-center gap-3 rounded-[10px] px-2.5 py-2 text-left hover:bg-[#1E1E1E] transition-colors"
        >
          <span
            class="h-4.5 w-4.5 rounded-[5px] border-[1.5px] flex items-center justify-center shrink-0 transition-colors"
            style="border-color: {checked ? col : '#555'}; background-color: {checked ? col : 'transparent'};"
          >
            {#if checked}
              <UI_ICONS.Check size={12} class="text-black" strokeWidth={3} />
            {/if}
          </span>
          <AppIcon name={tag.icon ?? 'tag'} size={15} color={col} />
          <span class="text-[14px] text-[var(--text-primary)] truncate">#{tag.name}</span>
        </button>

        {#each childTags(tag.id) as sub (sub.id)}
          {@const subChecked = selectedSet.has(sub.id)}
          {@const subCol = sub.color ?? col}
          <button
            type="button"
            onclick={() => toggleTag(sub.id)}
            class="w-full flex items-center gap-3 rounded-[10px] pl-9 pr-2.5 py-1.5 text-left hover:bg-[#1E1E1E] transition-colors"
          >
            <span
              class="h-4.5 w-4.5 rounded-[5px] border-[1.5px] flex items-center justify-center shrink-0 transition-colors"
              style="border-color: {subChecked ? subCol : '#555'}; background-color: {subChecked ? subCol : 'transparent'};"
            >
              {#if subChecked}
                <UI_ICONS.Check size={12} class="text-black" strokeWidth={3} />
              {/if}
            </span>
            <AppIcon name={sub.icon ?? 'tag'} size={14} color={subCol} />
            <span class="text-[13.5px] text-[var(--text-primary)] truncate">#{sub.name}</span>
          </button>
        {/each}
      {/each}
    </div>

    <!-- Bottom Clear Button (no divider line) -->
    <div class="pt-1 flex justify-center">
      <button
        type="button"
        onclick={() => (showConfirmClear = true)}
        class="text-[13.5px] font-medium text-[#EF4444] hover:underline py-1 px-4"
      >
        {i18n.t('common.clear')}
      </button>
    </div>
  </div>
</div>

{#if showConfirmClear}
  <ConfirmClearModal
    onCancel={() => (showConfirmClear = false)}
    onConfirm={() => {
      selectedIds = [];
      showConfirmClear = false;
      onChange?.([]);
    }}
  />
{/if}
