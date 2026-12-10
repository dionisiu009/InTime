<script lang="ts">
  import type { ObjectCardDto, ObjectType } from '$lib/domain/types';
  import { appStore } from '$lib/application/appStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { ipc } from '$lib/infrastructure/ipc';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import ObjectCard from '$lib/presentation/cards/ObjectCard.svelte';

  const TYPES: ObjectType[] = [
    'task', 'note', 'habit', 'person', 'transaction', 'file',
    'meeting', 'voice_note', 'link', 'significant_date', 'book', 'secret',
  ];

  let query = $state('');
  let selectedType = $state<ObjectType | null>(null);
  let results = $state<ObjectCardDto[]>([]);

  async function runSearch() {
    try {
      results = await ipc.searchObjects(query, selectedType);
    } catch (err) {
      appStore.showError(err);
    }
  }

  $effect(() => {
    void runSearch();
  });
</script>

<div class="max-w-3xl mx-auto py-2 flex flex-col gap-3">
  <div class="relative">
    <UI_ICONS.Search size={16} class="absolute left-3.5 top-1/2 -translate-y-1/2 text-[var(--text-secondary)]" />
    <input
      type="text"
      bind:value={query}
      oninput={runSearch}
      placeholder={i18n.t('common.search')}
      class="w-full rounded-[14px] bg-[var(--surface-card)] border border-[var(--border-default)] pl-10 pr-4 py-2.5 text-sm text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent)]"
    />
  </div>

  <!-- Contextual Type Chips -->
  <div class="flex gap-1.5 overflow-x-auto pb-1">
    <button
      type="button"
      onclick={() => (selectedType = null)}
      class="rounded-full px-3 py-1 text-xs font-medium shrink-0 border {selectedType === null
        ? 'border-[var(--accent)] bg-[var(--accent-tint)] text-[var(--accent)]'
        : 'border-[var(--border-default)] bg-[var(--surface-card)] text-[var(--text-secondary)]'}"
    >
      {i18n.t('common.all')}
    </button>
    {#each TYPES as ot}
      <button
        type="button"
        onclick={() => (selectedType = selectedType === ot ? null : ot)}
        class="rounded-full px-3 py-1 text-xs font-medium shrink-0 border {selectedType === ot
          ? 'border-[var(--accent)] bg-[var(--accent-tint)] text-[var(--accent)]'
          : 'border-[var(--border-default)] bg-[var(--surface-card)] text-[var(--text-secondary)]'}"
      >
        {i18n.t(`type.${ot}`)}
      </button>
    {/each}
  </div>

  {#if results.length === 0}
    <div class="rounded-[14px] bg-[var(--surface-card)] border border-[var(--border-default)] p-8 text-center text-sm text-[var(--text-secondary)]">
      {i18n.t('common.empty')}
    </div>
  {:else}
    <div class="flex flex-col gap-[6px]">
      {#each results as obj (obj.id)}
        <ObjectCard object={obj} viewMode={appStore.settings.defaultCardViewMode} />
      {/each}
    </div>
  {/if}
</div>
