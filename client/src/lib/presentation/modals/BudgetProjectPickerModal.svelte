<script lang="ts">
  import { budgetStore } from '$lib/application/budgetStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';

  const projects = $derived(budgetStore.overview?.projects ?? []);
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="fixed inset-0 z-[70] bg-black/75 flex items-end sm:items-center justify-center p-0 sm:p-4"
  onclick={() => (budgetStore.projectPickerOpen = false)}
>
  <div
    class="w-full max-w-md rounded-t-[20px] sm:rounded-[18px] bg-[#121214] border border-[var(--border-default)] p-4 flex flex-col gap-3 max-h-[82vh]"
    onclick={(e) => e.stopPropagation()}
  >
    <div class="flex items-center justify-between">
      <h3 class="font-headline text-[15.5px] font-semibold text-[var(--text-primary)]">
        {i18n.t('budget.pin_projects')}
      </h3>
      <button
        type="button"
        onclick={() => (budgetStore.projectPickerOpen = false)}
        class="h-7 w-7 rounded-full hover:bg-white/10 flex items-center justify-center text-[var(--text-secondary)]"
      >
        <UI_ICONS.X size={16} />
      </button>
    </div>

    <div class="flex-1 overflow-y-auto flex flex-col gap-1.5">
      {#each projects as proj (proj.projectId)}
        <button
          type="button"
          onclick={() => void budgetStore.toggleProjectPin(proj.projectId, !proj.budgetPinned)}
          class="w-full flex items-center justify-between gap-3 rounded-[12px] px-3 py-2.5 bg-[#18181B] border transition-colors {proj.budgetPinned
            ? 'border-[#F5B731]/55'
            : 'border-white/5 hover:border-white/15'}"
        >
          <div class="flex items-center gap-2.5 min-w-0">
            <span
              class="h-8 w-8 rounded-full flex items-center justify-center shrink-0"
              style="background-color: color-mix(in srgb, {proj.color ?? '#4B8BFF'} 18%, #000); border: 1px solid {proj.color ?? '#4B8BFF'};"
            >
              <AppIcon name={proj.icon ?? 'folder'} size={16} color={proj.color ?? '#4B8BFF'} />
            </span>
            <span class="text-sm font-medium text-[var(--text-primary)] truncate">
              {proj.title}
            </span>
          </div>

          <span
            class="h-7 w-7 rounded-full flex items-center justify-center shrink-0 transition-colors {proj.budgetPinned
              ? 'bg-[#F5B731]/20 text-[#F5B731]'
              : 'text-[#6E6E73]'}"
          >
            <UI_ICONS.Pin size={15} />
          </span>
        </button>
      {/each}
    </div>

    <div class="flex justify-end pt-1">
      <button
        type="button"
        onclick={() => (budgetStore.projectPickerOpen = false)}
        class="rounded-[10px] bg-[var(--accent)] text-[var(--on-accent)] px-5 py-1.5 text-xs font-semibold"
      >
        {i18n.t('common.done')}
      </button>
    </div>
  </div>
</div>
