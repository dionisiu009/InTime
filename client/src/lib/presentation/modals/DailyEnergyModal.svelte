<script lang="ts">
  import { untrack } from 'svelte';
  import { appStore } from '$lib/application/appStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';

  interface Props {
    onClose: () => void;
  }

  let { onClose }: Props = $props();

  const ENERGY_VALUES = Array.from({ length: 30 }, (_, i) => i + 1); // 1..30 (1 tick = 1 energy)

  let selectedIdx = $state(
    untrack(() => Math.min(29, Math.max(0, Math.round(appStore.settings.dailyEnergyBudget) - 1))),
  );
  const currentEnergy = $derived(ENERGY_VALUES[selectedIdx] ?? 12);

  let saveTimer: ReturnType<typeof setTimeout> | null = null;
  let dragging = false;
  let dragStartX = 0;
  let dragBaseIdx = 0;

  function applyLive(nextIdx: number) {
    const clamped = Math.min(ENERGY_VALUES.length - 1, Math.max(0, nextIdx));
    if (clamped === selectedIdx) return;
    selectedIdx = clamped;
    const val = ENERGY_VALUES[clamped];
    appStore.settings = { ...appStore.settings, dailyEnergyBudget: val };
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(async () => {
      await appStore.saveSettings({ dailyEnergyBudget: val });
    }, 120);
  }

  function flushAndClose() {
    if (saveTimer) {
      clearTimeout(saveTimer);
      saveTimer = null;
      void appStore.saveSettings({ dailyEnergyBudget: currentEnergy });
    }
    onClose();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="fixed inset-0 z-[75] bg-black/75 flex items-center justify-center p-4" onclick={flushAndClose}>
  <div
    class="w-full max-w-[360px] rounded-[20px] bg-[#141414] border border-[var(--border-default)] p-4 animate-modal-pop shadow-2xl flex flex-col gap-4"
    onclick={(e) => e.stopPropagation()}
  >
    <div class="flex items-center justify-between">
      <div class="flex items-center gap-2 text-[14.5px] font-medium text-[var(--text-primary)]">
        <UI_ICONS.Zap size={16} class="text-[var(--accent)]" />
        <span>{i18n.t('scheduler.energy_budget')}</span>
      </div>
      <span class="font-mono-num text-[20px] font-bold text-[var(--accent)]">
        {currentEnergy}
      </span>
    </div>

    <!-- Centered Overflow-Hidden Ruler (1 tick = 1 energy unit) -->
    <div
      role="slider"
      tabindex="0"
      aria-label={i18n.t('scheduler.energy_budget')}
      aria-valuemin={1}
      aria-valuemax={30}
      aria-valuenow={currentEnergy}
      class="relative h-14 w-full overflow-hidden select-none touch-none cursor-ew-resize"
      onpointerdown={(e) => {
        dragging = true;
        dragStartX = e.clientX;
        dragBaseIdx = selectedIdx;
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
      }}
      onpointermove={(e) => {
        if (!dragging) return;
        const delta = Math.round((dragStartX - e.clientX) / 20);
        applyLive(dragBaseIdx + delta);
      }}
      onpointerup={() => (dragging = false)}
      onpointercancel={() => (dragging = false)}
      onwheel={(e) => {
        e.preventDefault();
        const dir = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
        if (Math.abs(dir) < 4) return;
        applyLive(selectedIdx + (dir > 0 ? 1 : -1));
      }}
    >
      <div
        class="absolute top-0 bottom-0 left-1/2 transition-transform duration-150 ease-out"
        style="transform: translateX({-(selectedIdx * 20)}px);"
      >
        {#each ENERGY_VALUES as val, idx (val)}
          {@const isCenter = idx === selectedIdx}
          <button
            type="button"
            aria-label={`${val}`}
            onclick={() => applyLive(idx)}
            class="absolute top-1/2 -translate-x-1/2 -translate-y-1/2 w-5 h-14 flex flex-col items-center justify-center"
            style="left: {idx * 20}px;"
          >
            <span
              class="rounded-full transition-all duration-150 {isCenter
                ? 'w-[3px] h-9 bg-[var(--accent)] shadow-[0_0_10px_rgba(255,122,0,0.45)]'
                : val % 5 === 0
                  ? 'w-[1.5px] h-5 bg-[#6E6E73]'
                  : 'w-[1.5px] h-3.5 bg-[#48484A]'}"
            ></span>
          </button>
        {/each}
      </div>
    </div>

    <div class="flex justify-end">
      <button
        type="button"
        onclick={flushAndClose}
        class="text-[13.5px] font-semibold text-[var(--accent)] hover:brightness-110"
      >
        {i18n.t('common.done')}
      </button>
    </div>
  </div>
</div>
