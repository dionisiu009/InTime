<script lang="ts">
  import { untrack } from 'svelte';
  import type { Chronotype } from '$lib/domain/types';
  import { appStore } from '$lib/application/appStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';

  interface Props {
    onClose: () => void;
  }

  let { onClose }: Props = $props();

  // 00:00..23:55 in 5-min steps (288 ticks)
  const TIME_STEPS = Array.from({ length: 288 }, (_, i) => i * 5);

  function closestStepIdx(min: number): number {
    const wrapped = ((Math.round(min / 5) * 5) % 1440 + 1440) % 1440;
    return Math.min(TIME_STEPS.length - 1, Math.max(0, Math.round(wrapped / 5)));
  }

  function fmtTime(min: number): string {
    const wrapped = ((Math.round(min) % 1440) + 1440) % 1440;
    const h = Math.floor(wrapped / 60);
    const m = wrapped % 60;
    return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`;
  }

  let wakeIdx = $state(untrack(() => closestStepIdx(appStore.settings.defaultSleepEndMin ?? appStore.settings.sleepEndMin ?? 7 * 60)));
  let sleepIdx = $state(untrack(() => closestStepIdx(appStore.settings.defaultSleepStartMin ?? appStore.settings.sleepStartMin ?? 23 * 60)));
  let chronotype = $state<Chronotype>(untrack(() => appStore.settings.chronotype ?? 'normal'));

  const wakeMin = $derived(TIME_STEPS[wakeIdx] ?? 7 * 60);
  const sleepMin = $derived(TIME_STEPS[sleepIdx] ?? 23 * 60);

  const CHRONOTYPES: Array<{ id: Chronotype; labelKey: string }> = [
    { id: 'lark', labelKey: 'biorhythms.chronotype.lark' },
    { id: 'normal', labelKey: 'biorhythms.chronotype.normal' },
    { id: 'owl', labelKey: 'biorhythms.chronotype.owl' },
  ];

  let activeDragKey: 'wake' | 'sleep' | null = null;
  let dragStartX = 0;
  let dragBaseIdx = 0;

  function makeDragHandlers(
    key: 'wake' | 'sleep',
    getIdx: () => number,
    setIdx: (n: number) => void,
  ) {
    return {
      onpointerdown: (e: PointerEvent) => {
        activeDragKey = key;
        dragStartX = e.clientX;
        dragBaseIdx = getIdx();
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
      },
      onpointermove: (e: PointerEvent) => {
        if (activeDragKey !== key) return;
        const delta = Math.round((dragStartX - e.clientX) / 14);
        const next = ((dragBaseIdx + delta) % TIME_STEPS.length + TIME_STEPS.length) % TIME_STEPS.length;
        setIdx(next);
      },
      onpointerup: () => {
        if (activeDragKey === key) activeDragKey = null;
      },
      onpointercancel: () => {
        if (activeDragKey === key) activeDragKey = null;
      },
      onwheel: (e: WheelEvent) => {
        e.preventDefault();
        const dir = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
        if (Math.abs(dir) < 4) return;
        const step = dir > 0 ? 1 : -1;
        const next = ((getIdx() + step) % TIME_STEPS.length + TIME_STEPS.length) % TIME_STEPS.length;
        setIdx(next);
      },
    };
  }

  const wakeHandlers = makeDragHandlers('wake', () => wakeIdx, (n) => (wakeIdx = n));
  const sleepHandlers = makeDragHandlers('sleep', () => sleepIdx, (n) => (sleepIdx = n));

  async function saveAndClose() {
    const patch = {
      defaultSleepEndMin: wakeMin,
      defaultSleepStartMin: sleepMin,
      chronotype,
    };
    await appStore.saveSettings(patch);
    onClose();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="fixed inset-0 z-[75] bg-black/75 flex items-center justify-center p-3 sm:p-4" onclick={saveAndClose}>
  <div
    class="w-full max-w-[400px] rounded-[22px] bg-[#121212] border border-[var(--border-default)] p-4 animate-modal-pop shadow-2xl flex flex-col gap-3.5"
    onclick={(e) => e.stopPropagation()}
  >
    <!-- Header -->
    <div class="flex items-center justify-between gap-2">
      <div class="flex items-center gap-2 text-[14.5px] font-medium text-[var(--text-primary)]">
        <UI_ICONS.Moon size={16} class="text-[var(--accent)]" />
        <span>{i18n.t('biorhythms.title')}</span>
      </div>
      <button
        type="button"
        onclick={onClose}
        aria-label={i18n.t('common.close')}
        class="h-7 w-7 rounded-full text-[var(--text-secondary)] hover:text-white hover:bg-[var(--surface-popover)] inline-flex items-center justify-center"
      >
        <UI_ICONS.X size={16} />
      </button>
    </div>

    <!-- Base Wake Time Ruler -->
    <div class="rounded-[16px] bg-[#181818] border border-[var(--border-default)] p-3.5 flex flex-col gap-2">
      <div class="flex items-center justify-between">
        <span class="text-[13.5px] text-[#8E8E93]">{i18n.t('biorhythms.base_wake')}</span>
        <span class="font-mono-num text-[17px] font-semibold text-[var(--accent)]">{fmtTime(wakeMin)}</span>
      </div>
      <div
        role="slider"
        tabindex="0"
        aria-label={i18n.t('biorhythms.base_wake')}
        aria-valuemin={0}
        aria-valuemax={1435}
        aria-valuenow={wakeMin}
        class="relative h-12 w-full overflow-hidden select-none touch-none cursor-ew-resize"
        onpointerdown={wakeHandlers.onpointerdown}
        onpointermove={wakeHandlers.onpointermove}
        onpointerup={wakeHandlers.onpointerup}
        onpointercancel={wakeHandlers.onpointercancel}
        onwheel={wakeHandlers.onwheel}
      >
        <div
          class="absolute top-0 bottom-0 left-1/2 transition-transform duration-100 ease-out"
          style="transform: translateX({-(wakeIdx * 14)}px);"
        >
          {#each TIME_STEPS as val, idx (val)}
            {@const isCenter = idx === wakeIdx}
            {@const isHour = val % 60 === 0}
            {@const isQuarter = val % 15 === 0}
            {#if Math.abs(idx - wakeIdx) <= 20}
              <button
                type="button"
                aria-label={fmtTime(val)}
                onclick={() => (wakeIdx = idx)}
                class="absolute top-1/2 -translate-x-1/2 -translate-y-1/2 w-3.5 h-12 flex items-center justify-center"
                style="left: {idx * 14}px;"
              >
                <span
                  class="rounded-full transition-all duration-100 {isCenter
                    ? 'w-[3px] h-8 bg-[var(--accent)] shadow-[0_0_10px_rgba(255,122,0,0.45)]'
                    : isHour
                      ? 'w-[1.5px] h-5 bg-[#8E8E93]'
                      : isQuarter
                        ? 'w-[1.5px] h-3.5 bg-[#5A5A5E]'
                        : 'w-[1px] h-2 bg-[#3A3A3C]'}"
                ></span>
              </button>
            {/if}
          {/each}
        </div>
      </div>
    </div>

    <!-- Base Sleep Time Ruler -->
    <div class="rounded-[16px] bg-[#181818] border border-[var(--border-default)] p-3.5 flex flex-col gap-2">
      <div class="flex items-center justify-between">
        <span class="text-[13.5px] text-[#8E8E93]">{i18n.t('biorhythms.base_sleep')}</span>
        <span class="font-mono-num text-[17px] font-semibold text-[var(--accent)]">{fmtTime(sleepMin)}</span>
      </div>
      <div
        role="slider"
        tabindex="0"
        aria-label={i18n.t('biorhythms.base_sleep')}
        aria-valuemin={0}
        aria-valuemax={1435}
        aria-valuenow={sleepMin}
        class="relative h-12 w-full overflow-hidden select-none touch-none cursor-ew-resize"
        onpointerdown={sleepHandlers.onpointerdown}
        onpointermove={sleepHandlers.onpointermove}
        onpointerup={sleepHandlers.onpointerup}
        onpointercancel={sleepHandlers.onpointercancel}
        onwheel={sleepHandlers.onwheel}
      >
        <div
          class="absolute top-0 bottom-0 left-1/2 transition-transform duration-100 ease-out"
          style="transform: translateX({-(sleepIdx * 14)}px);"
        >
          {#each TIME_STEPS as val, idx (val)}
            {@const isCenter = idx === sleepIdx}
            {@const isHour = val % 60 === 0}
            {@const isQuarter = val % 15 === 0}
            {#if Math.abs(idx - sleepIdx) <= 20}
              <button
                type="button"
                aria-label={fmtTime(val)}
                onclick={() => (sleepIdx = idx)}
                class="absolute top-1/2 -translate-x-1/2 -translate-y-1/2 w-3.5 h-12 flex items-center justify-center"
                style="left: {idx * 14}px;"
              >
                <span
                  class="rounded-full transition-all duration-100 {isCenter
                    ? 'w-[3px] h-8 bg-[var(--accent)] shadow-[0_0_10px_rgba(255,122,0,0.45)]'
                    : isHour
                      ? 'w-[1.5px] h-5 bg-[#8E8E93]'
                      : isQuarter
                        ? 'w-[1.5px] h-3.5 bg-[#5A5A5E]'
                        : 'w-[1px] h-2 bg-[#3A3A3C]'}"
                ></span>
              </button>
            {/if}
          {/each}
        </div>
      </div>
    </div>

    <!-- Chronotype Selector -->
    <div class="flex flex-col gap-2">
      <span class="text-[13px] font-medium text-[var(--text-secondary)] px-0.5">
        {i18n.t('biorhythms.chronotype')}
      </span>
      <div class="grid grid-cols-3 gap-1 rounded-[12px] bg-[#1B1B1B] p-1 border border-[var(--border-default)]">
        {#each CHRONOTYPES as ct (ct.id)}
          <button
            type="button"
            onclick={() => (chronotype = ct.id)}
            class="py-2 px-1 rounded-[9px] text-[12px] font-medium transition-colors truncate {chronotype === ct.id
              ? 'bg-[#282828] text-[var(--accent)]'
              : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
          >
            {i18n.t(ct.labelKey)}
          </button>
        {/each}
      </div>
    </div>

    <!-- Actions -->
    <div class="flex items-center justify-end gap-2 pt-1">
      <button
        type="button"
        onclick={onClose}
        class="px-4 py-2 rounded-[10px] text-[13.5px] text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--surface-popover)]"
      >
        {i18n.t('common.cancel')}
      </button>
      <button
        type="button"
        onclick={saveAndClose}
        class="px-5 py-2 rounded-[10px] text-[13.5px] font-semibold bg-[var(--accent)] text-[var(--on-accent)] hover:brightness-110"
      >
        {i18n.t('common.done')}
      </button>
    </div>
  </div>
</div>
