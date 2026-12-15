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

  export interface DurationEnergyResult {
    durationMin: number;
    energyKind: EnergyKind;
    energyValue: number;
  }

  interface Props {
    initialDurationMin?: number;
    initialEnergyKind?: EnergyKind;
    onChange?: (res: DurationEnergyResult) => void;
    onApply: (res: DurationEnergyResult) => void;
    onClose: () => void;
  }

  let {
    initialDurationMin = 30,
    initialEnergyKind = 'neutral',
    onChange,
    onApply,
    onClose,
  }: Props = $props();

  // Duration steps up to 12 hours (720 min)
  const DURATION_STEPS = [
    5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60,
    75, 90, 105, 120, 135, 150, 165, 180,
    210, 240, 270, 300, 330, 360, 390, 420, 450, 480, 510, 540, 570, 600, 630, 660, 690, 720,
  ];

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

  let durationIdx = $state(untrack(() => closestIdx(DURATION_STEPS, initialDurationMin, 5)));
  let energyIdx = $state(
    untrack(() => Math.max(0, ENERGY_LEVELS.findIndex((e) => e.kind === initialEnergyKind))),
  );

  const totalDurationMin = $derived(DURATION_STEPS[durationIdx] ?? 30);
  const currentEnergy = $derived(ENERGY_LEVELS[energyIdx] ?? ENERGY_LEVELS[1]);
  const computedEnergy = $derived(calculateEnergy(totalDurationMin, currentEnergy.kind));

  function formatHeaderDuration(total: number): string {
    if (total < 60) {
      return `${total} ${i18n.t('duration_modal.min_word')}`;
    }
    const h = Math.floor(total / 60);
    const m = total % 60;
    if (m === 0) return `${h} ${i18n.t('duration_modal.hour_word')}`;
    return `${h} ${i18n.t('duration_modal.hour_word')} ${m} ${i18n.t('duration_modal.min_word')}`;
  }

  let activeDragKey: string | null = null;
  let dragStartX = 0;
  let dragAccumIdx = 0;

  let hotTimer: ReturnType<typeof setTimeout> | null = null;
  function buildSnapshot(): DurationEnergyResult {
    return {
      durationMin: totalDurationMin,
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

  const durationHandlers = makeDragHandlers(
    'duration',
    () => durationIdx,
    (n) => (durationIdx = n),
    DURATION_STEPS.length - 1,
    18,
  );
  const energyHandlers = makeDragHandlers(
    'energy',
    () => energyIdx,
    (n) => (energyIdx = n),
    ENERGY_LEVELS.length - 1,
    52,
  );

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
    <!-- Top Section Title: Estimated Execution Time -->
    <div class="flex items-center justify-between gap-2">
      <div class="flex items-center gap-2 text-[14px] font-medium text-[var(--text-primary)]">
        <UI_ICONS.Timer size={16} class="text-[var(--text-secondary)]" />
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

    <!-- Main Duration Card (12-hour ruler, no Pomodoro tab) -->
    <div class="rounded-[16px] bg-[#181818] border border-[var(--border-default)] p-3.5 flex flex-col gap-3">
      <div class="flex items-center justify-between gap-2">
        <span class="text-[14px] text-[#8E8E93]">{i18n.t('duration_modal.mode_stopwatch')}</span>
        <span class="font-mono-num text-[17px] font-semibold text-[var(--accent)]">
          {formatHeaderDuration(totalDurationMin)}
        </span>
      </div>

      <!-- Centered Overflow-Hidden Duration Ruler (5m .. 12h) -->
      <div
        role="slider"
        tabindex="0"
        aria-label={i18n.t('duration_modal.estimated_duration')}
        aria-valuemin={DURATION_STEPS[0]}
        aria-valuemax={DURATION_STEPS[DURATION_STEPS.length - 1]}
        aria-valuenow={totalDurationMin}
        class="relative h-14 w-full overflow-hidden select-none touch-none cursor-ew-resize"
        onpointerdown={durationHandlers.onpointerdown}
        onpointermove={durationHandlers.onpointermove}
        onpointerup={durationHandlers.onpointerup}
        onpointercancel={durationHandlers.onpointercancel}
        onwheel={durationHandlers.onwheel}
      >
        <div
          class="absolute top-0 bottom-0 left-1/2 transition-transform duration-150 ease-out"
          style="transform: translateX({-(durationIdx * 18)}px);"
        >
          {#each DURATION_STEPS as m, idx (m)}
            {@const isCenter = idx === durationIdx}
            {@const isMajor = m % 60 === 0}
            {@const isMid = m % 15 === 0}
            <button
              type="button"
              aria-label={`${m} min`}
              onclick={() => {
                durationIdx = idx;
                scheduleHotEmit();
              }}
              class="absolute top-1/2 -translate-x-1/2 -translate-y-1/2 w-4.5 h-14 flex items-center justify-center"
              style="left: {idx * 18}px;"
            >
              <span
                class="rounded-full transition-all duration-150 {isCenter
                  ? 'w-[3px] h-9 bg-[var(--accent)] shadow-[0_0_10px_rgba(255,122,0,0.45)]'
                  : isMajor
                    ? 'w-[1.5px] h-6 bg-[#8E8E93]'
                    : isMid
                      ? 'w-[1.5px] h-4.5 bg-[#6E6E73]'
                      : 'w-[1.5px] h-3 bg-[#48484A]'}"
              ></span>
            </button>
          {/each}
        </div>
      </div>
    </div>

    <!-- Section Title: Mental Effort Guide -->
    <div class="flex items-center gap-2 text-[14px] font-medium text-[var(--text-primary)] pt-0.5">
      <UI_ICONS.Zap size={16} class="text-[var(--text-secondary)]" />
      <span>{i18n.t('duration_modal.estimated_effort')}</span>
    </div>

    <!-- Effort Card -->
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
        class="relative h-14 w-full overflow-hidden select-none touch-none cursor-ew-resize"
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
