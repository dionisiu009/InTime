<script lang="ts">
  import { appStore } from '$lib/application/appStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import ObjectCard from '$lib/presentation/cards/ObjectCard.svelte';

  const viewMode = $derived(appStore.settings.defaultCardViewMode);
</script>

<div class="max-w-3xl mx-auto py-2 flex flex-col gap-[6px]">
  {#if workspaceStore.objects.length === 0}
    <div class="rounded-[14px] bg-[var(--surface-card)] border border-[var(--border-default)] p-8 text-center text-sm text-[var(--text-secondary)]">
      {i18n.t('common.empty')}
    </div>
  {:else}
    {#each workspaceStore.objects as obj (obj.id)}
      <ObjectCard object={obj} {viewMode} />
    {/each}
  {/if}
</div>
