<script lang="ts">
  import type { CardViewMode, ObjectType } from '$lib/domain/types';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { getDefaultTypeColor, UI_ICONS } from '$lib/infrastructure/icons';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';
  import ObjectCard from '$lib/presentation/cards/ObjectCard.svelte';

  interface Props {
    excludeObjectId: string;
    existingLinkedIds?: string[];
    onConfirm: (selectedIds: string[]) => Promise<void>;
    onClose: () => void;
  }

  let {
    excludeObjectId,
    existingLinkedIds = [],
    onConfirm,
    onClose,
  }: Props = $props();

  const FILTER_TYPES: ObjectType[] = [
    'task',
    'note',
    'transaction',
    'file',
    'link',
    'significant_date',
    'habit',
    'person',
    'meeting',
    'voice_note',
    'book',
    'secret',
  ];

  let query = $state('');
  let selectedTypes = $state<Set<ObjectType>>(new Set());
  let pickedIds = $state<Set<string>>(new Set());
  let cardViewMode = $state<CardViewMode>('medium');
  let showViewMenu = $state(false);
  let submitting = $state(false);

  const existingSet = $derived(new Set(existingLinkedIds));

  const viewModeLabel = $derived(
    cardViewMode === 'compact'
      ? i18n.t('editor.view_small')
      : cardViewMode === 'large'
        ? i18n.t('editor.view_large')
        : i18n.t('editor.view_medium'),
  );

  const filteredObjects = $derived(
    workspaceStore.allObjects.filter((obj) => {
      if (obj.id === excludeObjectId || existingSet.has(obj.id)) return false;
      if (selectedTypes.size > 0 && !selectedTypes.has(obj.type)) return false;
      if (query.trim()) {
        const q = query.trim().toLowerCase();
        return (
          obj.title.toLowerCase().includes(q) ||
          obj.description.toLowerCase().includes(q)
        );
      }
      return true;
    }),
  );

  function toggleType(t: ObjectType) {
    const next = new Set(selectedTypes);
    if (next.has(t)) next.delete(t);
    else next.add(t);
    selectedTypes = next;
  }

  function togglePick(id: string) {
    const next = new Set(pickedIds);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    pickedIds = next;
  }

  async function confirmAdd() {
    if (pickedIds.size === 0 || submitting) return;
    submitting = true;
    try {
      await onConfirm([...pickedIds]);
      onClose();
    } finally {
      submitting = false;
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="fixed inset-0 z-[75] bg-black/80 flex items-center justify-center p-0 sm:p-4"
  onclick={onClose}
>
  <div
    class="relative w-full h-full sm:h-auto sm:max-h-[88vh] sm:max-w-lg sm:rounded-[20px] bg-black border-0 sm:border sm:border-[var(--border-default)] flex flex-col overflow-hidden animate-modal-pop"
    onclick={(e) => {
      e.stopPropagation();
      if (showViewMenu) showViewMenu = false;
    }}
  >
    <!-- Top Bar: Title + ViewMode Switcher + Close -->
    <div class="px-4 pt-4 pb-2 flex items-center justify-between gap-2 shrink-0">
      <h2 class="text-[16px] font-semibold text-[#FFFFFF]">{i18n.t('relations.search_title')}</h2>

      <div class="flex items-center gap-2 relative">
        <button
          type="button"
          onclick={(e) => {
            e.stopPropagation();
            showViewMenu = !showViewMenu;
          }}
          class="inline-flex items-center gap-1 text-[12.5px] font-medium text-[#9A9EA7] hover:text-white px-2 py-1 rounded-lg hover:bg-[var(--surface-card)] transition-colors"
        >
          <span>{viewModeLabel}</span>
          <UI_ICONS.ChevronDown size={13} />
        </button>

        {#if showViewMenu}
          <div
            class="absolute right-8 top-9 z-40 w-36 rounded-[12px] bg-[var(--surface-popover)] border border-[var(--border-default)] shadow-xl p-1 flex flex-col gap-0.5 animate-modal-pop"
            onclick={(e) => e.stopPropagation()}
          >
            {#each (['compact', 'medium', 'large'] as const) as mode}
              {@const lbl =
                mode === 'compact'
                  ? i18n.t('editor.view_small')
                  : mode === 'large'
                    ? i18n.t('editor.view_large')
                    : i18n.t('editor.view_medium')}
              <button
                type="button"
                onclick={() => {
                  cardViewMode = mode;
                  showViewMenu = false;
                }}
                class="w-full px-2.5 py-1.5 rounded-[8px] text-left text-[12.5px] flex items-center justify-between hover:bg-[var(--surface-popover-alt)] {cardViewMode === mode
                  ? 'text-[var(--accent)] font-medium'
                  : 'text-[var(--text-primary)]'}"
              >
                <span>{lbl}</span>
                {#if cardViewMode === mode}
                  <UI_ICONS.Check size={13} class="text-[var(--accent)]" />
                {/if}
              </button>
            {/each}
          </div>
        {/if}

        <button
          type="button"
          onclick={onClose}
          aria-label={i18n.t('common.close')}
          class="h-8 w-8 rounded-full flex items-center justify-center text-[#9A9EA7] hover:text-white hover:bg-[var(--surface-card)]"
        >
          <UI_ICONS.X size={17} />
        </button>
      </div>
    </div>

    <!-- Search Field -->
    <div class="px-4 pb-2 shrink-0">
      <div class="relative flex items-center">
        <UI_ICONS.Search size={15} class="absolute left-3 text-[#8E8E93] pointer-events-none" />
        <input
          type="text"
          bind:value={query}
          placeholder={i18n.t('relations.search_placeholder')}
          class="w-full rounded-[12px] bg-[#141416] border border-[#2C2C30] pl-9 pr-3 py-2 text-[13.5px] text-[#FFFFFF] placeholder:text-[#6E6E73] focus:outline-none focus:border-[var(--accent)]"
        />
      </div>
    </div>

    <!-- Type Filter Strip -->
    <div class="px-4 pb-2.5 flex items-center gap-3 overflow-x-auto no-scrollbar shrink-0">
      {#each FILTER_TYPES as ot}
        {@const col = getDefaultTypeColor(ot)}
        {@const active = selectedTypes.has(ot)}
        <button
          type="button"
          onclick={() => toggleType(ot)}
          class="inline-flex items-center gap-1.5 text-[12px] shrink-0 transition-opacity {active ||
          selectedTypes.size === 0
            ? 'opacity-100'
            : 'opacity-45 hover:opacity-80'}"
          style="color: {active ? col : selectedTypes.size === 0 ? '#9A9EA7' : '#6E6E73'};"
        >
          <AppIcon fallbackType={ot} size={13} color={active ? col : '#9A9EA7'} />
          <span>{i18n.t(`type.${ot}`)}</span>
        </button>
      {/each}
    </div>

    <!-- Scrollable Object Cards -->
    <div class="flex-1 overflow-y-auto px-4 pb-24 flex flex-col gap-2">
      {#if filteredObjects.length === 0}
        <p class="text-xs text-[#8E8E93] text-center py-10">{i18n.t('common.empty')}</p>
      {:else}
        {#each filteredObjects as item (item.id)}
          {@const selected = pickedIds.has(item.id)}
          <div class="rounded-[15px] transition-all {selected ? 'ring-1.5 ring-[var(--accent)]' : ''}">
            <ObjectCard
              object={item}
              viewMode={cardViewMode}
              onOpen={() => togglePick(item.id)}
            />
          </div>
        {/each}
      {/if}
    </div>

    <!-- Bottom Floating CTA Pill -->
    {#if pickedIds.size > 0}
      <div class="absolute bottom-5 left-0 right-0 flex justify-center pointer-events-none px-4">
        <button
          type="button"
          disabled={submitting}
          onclick={() => void confirmAdd()}
          class="pointer-events-auto rounded-full bg-[var(--accent)] text-[var(--on-accent)] px-6 py-2.5 text-[14px] font-semibold shadow-xl hover:brightness-110 active:scale-95 transition-all"
        >
          {i18n.t('relations.add_count', { count: pickedIds.size })}
        </button>
      </div>
    {/if}
  </div>
</div>
