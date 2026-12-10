<script lang="ts">
  import { untrack } from 'svelte';
  import type { EnergyKind } from '$lib/domain/types';
  import {
    ENERGY_LEVELS,
    calculateEnergy,
    formatEnergyDisplay,
  } from '$lib/domain/energyLevels';
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import EnergyIcon from '$lib/presentation/common/EnergyIcon.svelte';
  import TomatoIcon from '$lib/presentation/common/TomatoIcon.svelte';

  export interface DurationEnergyResult {
    mode: 'pomodoro' | 'stopwatch';
    durationMin: number;
    pomoCount: number;
    pomoLenMin: number;
    shortBreakMin: number;
    shortBreakEvery: number;
    longBreakMin: number;
    longBreakEvery: number;
    energyKind: EnergyKind;
    energyValue: number;
  }

  interface Props {
    initialMode?: 'pomodoro' | 'stopwatch';
    initialDurationMin?: number;
    initialPomoCount?: number;
    initialPomoLenMin?: number;
    initialShortBreakMin?: number;
    initialShortBreakEvery?: number;
    initialLongBreakMin?: number;
    initialLongBreakEvery?: number;
    initialEnergyKind?: EnergyKind;
    onChange?: (res: DurationEnergyResult) => void;
    onApply: (res: DurationEnergyResult) => void;
    onClose: () => void;
  }

  let {
    initialMode = 'pomodoro',
    initialDurationMin = 25,
    initialPomoCount = 2,
    initialPomoLenMin = 25,
    initialShortBreakMin = 5,
    initialShortBreakEvery = 1,
    initialLongBreakMin = 15,
    initialLongBreakEvery = 4,
    initialEnergyKind = 'neutral',
    onChange,
    onApply,
    onClose,
  }: Props = $props();

  const POMO_COUNTS = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
  const POMO_LEN_STEPS = [5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60];
  const SHORT_BREAK_STEPS = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
  const LONG_BREAK_STEPS = [5, 10, 15, 20, 25, 30, 35, 40, 45];
  const STOPWATCH_STEPS = [5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 75, 90, 105, 120, 135, 150, 180];

  function closestIdx(arr: number[], target: number, fallback: number): number {
    const exact = arr.indexOf(target);
    if (exact >= 0) return exact;
    let best = fallback;
    let bestDiff = Infinity;
    for (let i = 0; i < arr.length; i++) {
      const d = Math.abs(arr[i] - target);
      if (d < bestDiff) {
        bestDiff = d;
        best = i;
      }
    }
    return best;
  }

  let mode = $state<'pomodoro' | 'stopwatch'>(untrack(() => initialMode));
  let showAdvanced = $state(false);

  let pomoIdx = $state(untrack(() => closestIdx(POMO_COUNTS, initialPomoCount, 1)));
  let pomoLenIdx = $state(untrack(() => closestIdx(POMO_LEN_STEPS, initialPomoLenMin, 4)));
  let shortMinIdx = $state(untrack(() => closestIdx(SHORT_BREAK_STEPS, initialShortBreakMin, 4)));
  let shortEvery = $state(untrack(() => Math.max(1, initialShortBreakEvery)));
  let longMinIdx = $state(untrack(() => closestIdx(LONG_BREAK_STEPS, initialLongBreakMin, 2)));
  let longEvery = $state(untrack(() => Math.max(2, initialLongBreakEvery)));
  let stopwatchIdx = $state(untrack(() => closestIdx(STOPWATCH_STEPS, initialDurationMin, 4)));

  let energyIdx = $state(
    untrack(() => Math.max(0, ENERGY_LEVELS.findIndex((e) => e.kind === initialEnergyKind))),
  );

  const pomoCount = $derived(POMO_COUNTS[pomoIdx] ?? 1);
  const pomoLenMin = $derived(POMO_LEN_STEPS[pomoLenIdx] ?? 25);
  const shortBreakMin = $derived(SHORT_BREAK_STEPS[shortMinIdx] ?? 5);
  const longBreakMin = $derived(LONG_BREAK_STEPS[longMinIdx] ?? 15);
  const stopwatchMin = $derived(STOPWATCH_STEPS[stopwatchIdx] ?? 25);

  const breakBreakdown = $derived.by(() => {
    let shortCount = 0;
    let longCount = 0;
    for (let i = 1; i < pomoCount; i++) {
      if (longEvery > 0 && i % longEvery === 0) {
        longCount++;
      } else if (shortEvery > 0 && i % shortEvery === 0) {
        shortCount++;
      }
    }
    return { shortCount, longCount };
  });

  const totalDurationMin = $derived(
    mode === 'pomodoro'
      ? pomoCount * pomoLenMin +
          breakBreakdown.shortCount * shortBreakMin +
          breakBreakdown.longCount * longBreakMin
      : stopwatchMin,
  );

  const currentEnergy = $derived(ENERGY_LEVELS[energyIdx] ?? ENERGY_LEVELS[1]);
  const computedEnergy = $derived(calculateEnergy(totalDurationMin, currentEnergy.kind));

  function formatMinutes(total: number): string {
    if (total < 60) {
      return `${total}${i18n.t('duration_modal.min_short')}`;
    }
    const h = Math.floor(total / 60);
    const m = total % 60;
    if (m === 0) return `${h}${i18n.t('duration_modal.hour_short')}`;
    return `${total}${i18n.t('duration_modal.min_short')} (${h} ${i18n.t('duration_modal.hour_word')} ${m} ${i18n.t('duration_modal.min_word')})`;
  }

  function formatHeaderDuration(total: number): string {
    if (total < 60) {
      return `${total} ${i18n.t('duration_modal.min_word')}`;
    }
    const h = Math.floor(total / 60);
    const m = total % 60;
    if (m === 0) return `${h} ${i18n.t('duration_modal.hour_word')}`;
    return `${h} ${i18n.t('duration_modal.hour_word')} ${m} ${i18n.t('duration_modal.min_word')}`;
  }

  // Unified drag/wheel/click state per centered slider
  let activeDragKey: string | null = null;
  let dragStartX = 0;
  let dragAccumIdx = 0;

  let hotTimer: ReturnType<typeof setTimeout> | null = null;
  function buildSnapshot(): DurationEnergyResult {
    return {
      mode,
      durationMin: totalDurationMin,
      pomoCount,
      pomoLenMin,
      shortBreakMin,
      shortBreakEvery: shortEvery,
      longBreakMin,
      longBreakEvery: longEvery,
      energyKind: currentEnergy.kind,
      energyValue: computedEnergy.signed,
    };
  }

  function scheduleHotEmit() {
    if (!onChange) return;
    if (hotTimer) clearTimeout(hotTimer);
    hotTimer = setTimeout(() => {
      hotTimer = null;
      onChange?.(buildSnapshot());
    }, 100);
  }

  function makeDragHandlers(
    key: string,
    getIdx: () => number,
    setIdx: (n: number) => void,
    maxIdx: number,
    stepPx: number,
  ) {
    return {
      onpointerdown: (e: PointerEvent) => {
        activeDragKey = key;
        dragStartX = e.clientX;
        dragAccumIdx = getIdx();
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
      },
      onpointermove: (e: PointerEvent) => {
        if (activeDragKey !== key) return;
        const dx = dragStartX - e.clientX;
        const deltaSteps = Math.round(dx / stepPx);
        const next = Math.min(maxIdx, Math.max(0, dragAccumIdx + deltaSteps));
        if (next !== getIdx()) {
          setIdx(next);
          scheduleHotEmit();
        }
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
        const next = Math.min(maxIdx, Math.max(0, getIdx() + step));
        if (next !== getIdx()) {
          setIdx(next);
          scheduleHotEmit();
        }
      },
    };
  }

  const mainRulerHandlers = $derived(
    mode === 'pomodoro'
      ? makeDragHandlers('main', () => pomoIdx, (n) => (pomoIdx = n), POMO_COUNTS.length - 1, 24)
      : makeDragHandlers('main_sw', () => stopwatchIdx, (n) => (stopwatchIdx = n), STOPWATCH_STEPS.length - 1, 20),
  );
  const pomoLenHandlers = makeDragHandlers('pomo_len', () => pomoLenIdx, (n) => (pomoLenIdx = n), POMO_LEN_STEPS.length - 1, 20);
  const shortBreakHandlers = makeDragHandlers('short_b', () => shortMinIdx, (n) => (shortMinIdx = n), SHORT_BREAK_STEPS.length - 1, 18);
  const longBreakHandlers = makeDragHandlers('long_b', () => longMinIdx, (n) => (longMinIdx = n), LONG_BREAK_STEPS.length - 1, 22);
  const energyHandlers = makeDragHandlers('energy', () => energyIdx, (n) => (energyIdx = n), ENERGY_LEVELS.length - 1, 52);

  function cycleShortEvery() {
    shortEvery = shortEvery >= 4 ? 1 : shortEvery + 1;
    scheduleHotEmit();
  }

  function cycleLongEvery() {
    longEvery = longEvery >= 6 ? 2 : longEvery + 1;
    scheduleHotEmit();
  }

  function saveAndClose() {
    if (hotTimer) {
      clearTimeout(hotTimer);
      hotTimer = null;
    }
    onApply(buildSnapshot());
  }
</script>

<!-- Centered Modal (.animate-modal-pop), click backdrop applies & closes -->
<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="fixed inset-0 z-[70] bg-black/75 flex items-center justify-center p-3 sm:p-4" onclick={saveAndClose}>
  <div
    class="w-full max-w-[400px] max-h-[90vh] overflow-y-auto rounded-[22px] bg-[#121212] border border-[var(--border-default)] p-4 animate-modal-pop shadow-2xl flex flex-col gap-3.5"
    onclick={(e) => e.stopPropagation()}
  >
    <!-- Top Section Title: Estimated Duration -->
    <div class="flex items-center justify-between gap-2">
      <div class="flex items-center gap-2 text-[14px] font-medium text-[var(--text-primary)]">
        {#if mode === 'pomodoro'}
          <TomatoIcon size={16} class="text-[var(--text-secondary)]" />
        {:else}
          <UI_ICONS.Timer size={16} class="text-[var(--text-secondary)]" />
        {/if}
        <span>{i18n.t('duration_modal.estimated_duration')}</span>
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

    <!-- Mode Switch: Pomodoro | Stopwatch -->
    <div class="grid grid-cols-2 gap-1 rounded-[12px] bg-[#1B1B1B] p-1 border border-[var(--border-default)]">
      <button
        type="button"
        onclick={() => {
          mode = 'pomodoro';
          scheduleHotEmit();
        }}
        class="py-1.5 rounded-[9px] text-[13px] font-medium transition-colors inline-flex items-center justify-center gap-1.5 {mode === 'pomodoro'
          ? 'bg-[#282828] text-[var(--accent)]'
          : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
      >
        <TomatoIcon size={14} />
        <span>{i18n.t('duration_modal.mode_pomo')}</span>
      </button>
      <button
        type="button"
        onclick={() => {
          mode = 'stopwatch';
          scheduleHotEmit();
        }}
        class="py-1.5 rounded-[9px] text-[13px] font-medium transition-colors {mode === 'stopwatch'
          ? 'bg-[#282828] text-[var(--accent)]'
          : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
      >
        {i18n.t('duration_modal.mode_stopwatch')}
      </button>
    </div>

    <!-- Main Duration Card -->
    <div class="rounded-[16px] bg-[#181818] border border-[var(--border-default)] p-3.5 flex flex-col gap-3">
      <!-- Top Row of Card -->
      <div class="flex items-center justify-between gap-2">
        {#if mode === 'pomodoro'}
          <span class="font-mono-num text-[17px] font-semibold text-[#FF7A00]">
            {pomoCount} pomo
          </span>
          <span class="font-mono-num text-[14px] text-[#8E8E93]">
            {formatHeaderDuration(totalDurationMin)}
          </span>
        {:else}
          <span class="text-[14px] text-[#8E8E93]">{i18n.t('duration_modal.mode_stopwatch')}</span>
          <span class="font-mono-num text-[17px] font-semibold text-[#FF7A00]">
            {formatHeaderDuration(stopwatchMin)}
          </span>
        {/if}
      </div>

      <!-- Centered Overflow-Hidden Main Ruler -->
      <div
        role="slider"
        tabindex="0"
        aria-label={i18n.t('duration_modal.estimated_duration')}
        aria-valuemin={mode === 'pomodoro' ? 1 : STOPWATCH_STEPS[0]}
        aria-valuemax={mode === 'pomodoro' ? 12 : STOPWATCH_STEPS[STOPWATCH_STEPS.length - 1]}
        aria-valuenow={mode === 'pomodoro' ? pomoCount : stopwatchMin}
        class="relative h-14 w-full overflow-hidden select-none touch-none cursor-ew-resize focus:outline-none"
        onpointerdown={mainRulerHandlers.onpointerdown}
        onpointermove={mainRulerHandlers.onpointermove}
        onpointerup={mainRulerHandlers.onpointerup}
        onpointercancel={mainRulerHandlers.onpointercancel}
        onwheel={mainRulerHandlers.onwheel}
      >
        {#if mode === 'pomodoro'}
          <div
            class="absolute top-0 bottom-0 left-1/2 transition-transform duration-150 ease-out"
            style="transform: translateX({-(pomoIdx * 24)}px);"
          >
            {#each POMO_COUNTS as n, idx (n)}
              {@const isCenter = idx === pomoIdx}
              <button
                type="button"
                aria-label={`${n} pomo`}
                onclick={() => {
                  pomoIdx = idx;
                  scheduleHotEmit();
                }}
                class="absolute top-1/2 -translate-x-1/2 -translate-y-1/2 w-5 h-14 flex flex-col items-center justify-center"
                style="left: {idx * 24}px;"
              >
                <span
                  class="rounded-full transition-all duration-150 {isCenter
                    ? 'w-[3px] h-9 bg-[#FF7A00] shadow-[0_0_10px_rgba(255,122,0,0.45)]'
                    : idx % 4 === 0
                      ? 'w-[1.5px] h-5 bg-[#6E6E73]'
                      : 'w-[1.5px] h-3.5 bg-[#48484A]'}"
                ></span>
              </button>
            {/each}
          </div>
        {:else}
          <div
            class="absolute top-0 bottom-0 left-1/2 transition-transform duration-150 ease-out"
            style="transform: translateX({-(stopwatchIdx * 20)}px);"
          >
            {#each STOPWATCH_STEPS as m, idx (m)}
              {@const isCenter = idx === stopwatchIdx}
              <button
                type="button"
                aria-label={`${m} min`}
                onclick={() => {
                  stopwatchIdx = idx;
                  scheduleHotEmit();
                }}
                class="absolute top-1/2 -translate-x-1/2 -translate-y-1/2 w-5 h-14 flex items-center justify-center"
                style="left: {idx * 20}px;"
              >
                <span
                  class="rounded-full transition-all duration-150 {isCenter
                    ? 'w-[3px] h-9 bg-[#FF7A00] shadow-[0_0_10px_rgba(255,122,0,0.45)]'
                    : m % 15 === 0
                      ? 'w-[1.5px] h-5 bg-[#6E6E73]'
                      : 'w-[1.5px] h-3.5 bg-[#48484A]'}"
                ></span>
              </button>
            {/each}
          </div>
        {/if}
      </div>

      <!-- Exact Colored Formula Row (Pomodoro mode) -->
      {#if mode === 'pomodoro'}
        <div class="flex flex-wrap items-center justify-center gap-1 font-mono-num text-[13px]">
          <span class="text-[#FF7A00] font-semibold">{pomoLenMin}×{pomoCount}</span>
          {#if breakBreakdown.shortCount > 0}
            <span class="text-[#8E8E93]">+</span>
            <span class="text-[#38BDF8] font-semibold">{shortBreakMin}×{breakBreakdown.shortCount}</span>
          {/if}
          {#if breakBreakdown.longCount > 0}
            <span class="text-[#8E8E93]">+</span>
            <span class="text-[#4B8BFF] font-semibold">{longBreakMin}×{breakBreakdown.longCount}</span>
          {/if}
          <span class="text-[#8E8E93]">= {formatMinutes(totalDurationMin)}</span>
        </div>

        <!-- Collapsible "Дополнительно" Section -->
        <div class="border-t border-[var(--border-default)] pt-2">
          <button
            type="button"
            onclick={() => (showAdvanced = !showAdvanced)}
            class="w-full flex items-center justify-between py-1 text-[13px] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
          >
            <span>{i18n.t('duration_modal.advanced')}</span>
            {#if showAdvanced}
              <UI_ICONS.ChevronUp size={16} />
            {:else}
              <UI_ICONS.ChevronDown size={16} />
            {/if}
          </button>

          {#if showAdvanced}
            <div class="mt-2.5 flex flex-col gap-3.5">
              <!-- 1. Duration of 1 Pomo (step 5m, #FF7A00) -->
              <div class="flex flex-col gap-1">
                <div class="grid grid-cols-3 items-center text-[12px]">
                  <span class="text-[#8E8E93] text-left truncate">{i18n.t('duration_modal.pomo_duration')}</span>
                  <span class="font-mono-num font-semibold text-[#FF7A00] text-center">
                    {pomoLenMin} {i18n.t('duration_modal.min_word')}
                  </span>
                  <span class="text-[#8E8E93] text-right truncate">1 {i18n.t('duration_modal.pomo_unit')}</span>
                </div>
                <div
                  role="slider"
                  tabindex="0"
                  aria-label={i18n.t('duration_modal.pomo_duration')}
                  aria-valuemin={5}
                  aria-valuemax={60}
                  aria-valuenow={pomoLenMin}
                  class="relative h-10 w-full overflow-hidden select-none touch-none cursor-ew-resize focus:outline-none"
                  onpointerdown={pomoLenHandlers.onpointerdown}
                  onpointermove={pomoLenHandlers.onpointermove}
                  onpointerup={pomoLenHandlers.onpointerup}
                  onpointercancel={pomoLenHandlers.onpointercancel}
                  onwheel={pomoLenHandlers.onwheel}
                >
                  <div
                    class="absolute top-0 bottom-0 left-1/2 transition-transform duration-150 ease-out"
                    style="transform: translateX({-(pomoLenIdx * 20)}px);"
                  >
                    {#each POMO_LEN_STEPS as val, idx (val)}
                      {@const isCenter = idx === pomoLenIdx}
                      <button
                        type="button"
                        aria-label={`${val} min`}
                        onclick={() => {
                          pomoLenIdx = idx;
                          scheduleHotEmit();
                        }}
                        class="absolute top-1/2 -translate-x-1/2 -translate-y-1/2 w-5 h-10 flex items-center justify-center"
                        style="left: {idx * 20}px;"
                      >
                        <span
                          class="rounded-full transition-all duration-150 {isCenter
                            ? 'w-[3px] h-7 bg-[#FF7A00]'
                            : val % 15 === 0
                              ? 'w-[1.5px] h-4 bg-[#6E6E73]'
                              : 'w-[1.5px] h-2.5 bg-[#48484A]'}"
                        ></span>
                      </button>
                    {/each}
                  </div>
                </div>
              </div>

              <!-- 2. Short break (step 1m, #38BDF8) -->
              <div class="flex flex-col gap-1">
                <div class="grid grid-cols-3 items-center text-[12px]">
                  <span class="text-[#8E8E93] text-left truncate">{i18n.t('duration_modal.short_break')}</span>
                  <span class="font-mono-num font-semibold text-[#38BDF8] text-center">
                    {shortBreakMin} {i18n.t('duration_modal.min_word')}
                  </span>
                  <button
                    type="button"
                    onclick={cycleShortEvery}
                    class="text-[#8E8E93] hover:text-[var(--text-primary)] text-right truncate"
                  >
                    {i18n.t('duration_modal.after_pomo', { count: shortEvery })}
                  </button>
                </div>
                <div
                  role="slider"
                  tabindex="0"
                  aria-label={i18n.t('duration_modal.short_break')}
                  aria-valuemin={1}
                  aria-valuemax={15}
                  aria-valuenow={shortBreakMin}
                  class="relative h-10 w-full overflow-hidden select-none touch-none cursor-ew-resize focus:outline-none"
                  onpointerdown={shortBreakHandlers.onpointerdown}
                  onpointermove={shortBreakHandlers.onpointermove}
                  onpointerup={shortBreakHandlers.onpointerup}
                  onpointercancel={shortBreakHandlers.onpointercancel}
                  onwheel={shortBreakHandlers.onwheel}
                >
                  <div
                    class="absolute top-0 bottom-0 left-1/2 transition-transform duration-150 ease-out"
                    style="transform: translateX({-(shortMinIdx * 18)}px);"
                  >
                    {#each SHORT_BREAK_STEPS as val, idx (val)}
                      {@const isCenter = idx === shortMinIdx}
                      <button
                        type="button"
                        aria-label={`${val} min`}
                        onclick={() => {
                          shortMinIdx = idx;
                          scheduleHotEmit();
                        }}
                        class="absolute top-1/2 -translate-x-1/2 -translate-y-1/2 w-4 h-10 flex items-center justify-center"
                        style="left: {idx * 18}px;"
                      >
                        <span
                          class="rounded-full transition-all duration-150 {isCenter
                            ? 'w-[3px] h-7 bg-[#38BDF8]'
                            : val % 5 === 0
                              ? 'w-[1.5px] h-4 bg-[#6E6E73]'
                              : 'w-[1.5px] h-2.5 bg-[#48484A]'}"
                        ></span>
                      </button>
                    {/each}
                  </div>
                </div>
              </div>

              <!-- 3. Long break (step 5m, #4B8BFF) -->
              <div class="flex flex-col gap-1">
                <div class="grid grid-cols-3 items-center text-[12px]">
                  <span class="text-[#8E8E93] text-left truncate">{i18n.t('duration_modal.long_break')}</span>
                  <span class="font-mono-num font-semibold text-[#4B8BFF] text-center">
                    {longBreakMin} {i18n.t('duration_modal.min_word')}
                  </span>
                  <button
                    type="button"
                    onclick={cycleLongEvery}
                    class="text-[#8E8E93] hover:text-[var(--text-primary)] text-right truncate"
                  >
                    {i18n.t('duration_modal.after_pomo', { count: longEvery })}
                  </button>
                </div>
                <div
                  role="slider"
                  tabindex="0"
                  aria-label={i18n.t('duration_modal.long_break')}
                  aria-valuemin={5}
                  aria-valuemax={45}
                  aria-valuenow={longBreakMin}
                  class="relative h-10 w-full overflow-hidden select-none touch-none cursor-ew-resize focus:outline-none"
                  onpointerdown={longBreakHandlers.onpointerdown}
                  onpointermove={longBreakHandlers.onpointermove}
                  onpointerup={longBreakHandlers.onpointerup}
                  onpointercancel={longBreakHandlers.onpointercancel}
                  onwheel={longBreakHandlers.onwheel}
                >
                  <div
                    class="absolute top-0 bottom-0 left-1/2 transition-transform duration-150 ease-out"
                    style="transform: translateX({-(longMinIdx * 22)}px);"
                  >
                    {#each LONG_BREAK_STEPS as val, idx (val)}
                      {@const isCenter = idx === longMinIdx}
                      <button
                        type="button"
                        aria-label={`${val} min`}
                        onclick={() => {
                          longMinIdx = idx;
                          scheduleHotEmit();
                        }}
                        class="absolute top-1/2 -translate-x-1/2 -translate-y-1/2 w-5 h-10 flex items-center justify-center"
                        style="left: {idx * 22}px;"
                      >
                        <span
                          class="rounded-full transition-all duration-150 {isCenter
                            ? 'w-[3px] h-7 bg-[#4B8BFF]'
                            : val % 15 === 0
                              ? 'w-[1.5px] h-4 bg-[#6E6E73]'
                              : 'w-[1.5px] h-2.5 bg-[#48484A]'}"
                        ></span>
                      </button>
                    {/each}
                  </div>
                </div>
              </div>
            </div>
          {/if}
        </div>
      {/if}
    </div>

    <!-- Section Title: Estimated Effort -->
    <div class="flex items-center gap-2 text-[14px] font-medium text-[var(--text-primary)] pt-0.5">
      <UI_ICONS.Zap size={16} class="text-[var(--text-secondary)]" />
      <span>{i18n.t('duration_modal.estimated_effort')}</span>
    </div>

    <!-- Effort Card (NO vertical line, NO borders/bg on icons, NO captions under icons) -->
    <div class="rounded-[16px] bg-[#181818] border border-[var(--border-default)] p-3.5 flex flex-col gap-3">
      <div class="flex items-center justify-between">
        <span class="text-[14px] text-[#8E8E93]">
          {i18n.t(currentEnergy.labelKey)}
        </span>
        <span
          class="font-mono-num text-[17px] font-bold"
          style="color: {currentEnergy.color};"
        >
          {formatEnergyDisplay(computedEnergy.signed)}
        </span>
      </div>

      <!-- Centered Overflow-Hidden Effort Icon Scale -->
      <div
        role="slider"
        tabindex="0"
        aria-label={i18n.t('duration_modal.estimated_effort')}
        aria-valuemin={0}
        aria-valuemax={ENERGY_LEVELS.length - 1}
        aria-valuenow={energyIdx}
        class="relative h-14 w-full overflow-hidden select-none touch-none cursor-ew-resize focus:outline-none"
        onpointerdown={energyHandlers.onpointerdown}
        onpointermove={energyHandlers.onpointermove}
        onpointerup={energyHandlers.onpointerup}
        onpointercancel={energyHandlers.onpointercancel}
        onwheel={energyHandlers.onwheel}
      >
        <div
          class="absolute top-0 bottom-0 left-1/2 transition-transform duration-150 ease-out"
          style="transform: translateX({-(energyIdx * 52)}px);"
        >
          {#each ENERGY_LEVELS as lvl, idx (lvl.kind)}
            {@const isCenter = idx === energyIdx}
            <button
              type="button"
              aria-label={i18n.t(lvl.labelKey)}
              onclick={() => {
                energyIdx = idx;
                scheduleHotEmit();
              }}
              class="absolute top-1/2 -translate-x-1/2 -translate-y-1/2 h-12 px-2 flex items-center justify-center transition-transform duration-150 {isCenter
                ? 'scale-125'
                : 'scale-95 hover:opacity-80'}"
              style="left: {idx * 52}px;"
            >
              <EnergyIcon kind={lvl.kind} active={isCenter} size={22} />
            </button>
          {/each}
        </div>
      </div>
    </div>

    <!-- Bottom Action Bar -->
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
