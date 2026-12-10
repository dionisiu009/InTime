<script lang="ts">
  import { untrack } from 'svelte';
  import { searchTimezones } from '$lib/domain/timezones';
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';

  interface Props {
    value: string;
    onChange: (tzId: string) => void;
    onClose: () => void;
  }

  let { value, onChange, onClose }: Props = $props();

  let search = $state('');
  let current = $state(untrack(() => value || 'Europe/Kyiv'));

  const results = $derived(searchTimezones(search, i18n.locale, 100));

  function selectZone(id: string) {
    current = id;
    onChange(id);
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="fixed inset-0 z-[80] bg-black/75 flex items-center justify-center p-4" onclick={onClose}>
  <div
    class="w-full max-w-[360px] max-h-[82vh] rounded-[22px] bg-[#161616] border border-[var(--border-default)] p-4 animate-modal-pop shadow-2xl flex flex-col gap-3"
    onclick={(e) => e.stopPropagation()}
  >
    <!-- Search bar (matches Stitch timezone modal) -->
    <div class="relative flex items-center rounded-[12px] bg-[#1D1D1F] border border-[var(--border-default)] px-3 py-2">
      <UI_ICONS.Search size={15} class="text-[var(--text-secondary)] shrink-0 mr-2" />
      <input
        type="text"
        bind:value={search}
        placeholder={i18n.t('date_sheet.timezone_search')}
        class="w-full bg-transparent text-[13.5px] text-[var(--text-primary)] placeholder:text-[var(--text-secondary)]"
      />
    </div>

    <!-- Scrollable Radio List (no box background, orange radio circle on active) -->
    <div class="flex-1 overflow-y-auto flex flex-col gap-1 pr-1 min-h-[240px]">
      {#each results as tz (tz.id)}
        {@const selected = current === tz.id}
        <button
          type="button"
          onclick={() => selectZone(tz.id)}
          class="w-full flex items-start gap-3 py-2 px-1 text-left transition-colors hover:opacity-90"
        >
          <span
            class="mt-0.5 h-4.5 w-4.5 rounded-full border-[1.8px] flex items-center justify-center shrink-0 transition-colors"
            style="border-color: {selected ? 'var(--accent)' : '#6E6E73'};"
          >
            {#if selected}
              <span class="h-2.5 w-2.5 rounded-full bg-[var(--accent)]"></span>
            {/if}
          </span>
          <span class="flex flex-col min-w-0">
            <span class="text-[13.5px] font-medium text-[var(--text-primary)] leading-snug truncate">
              {tz.city === tz.id ? tz.city : `${tz.city}, ${tz.offsetLabel}`}
            </span>
            <span class="text-[11.5px] text-[var(--text-secondary)] font-mono-num truncate">
              {tz.id}
            </span>
          </span>
        </button>
      {/each}
    </div>

    <!-- Footer: Отмена / ОК -->
    <div class="flex items-center justify-between pt-2">
      <button
        type="button"
        onclick={onClose}
        class="text-[14px] font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)] py-1 px-1"
      >
        {i18n.t('common.cancel')}
      </button>
      <button
        type="button"
        onclick={onClose}
        class="text-[14px] font-semibold text-[var(--accent)] hover:brightness-110 py-1 px-2"
      >
        {i18n.t('common.ok')}
      </button>
    </div>
  </div>
</div>
