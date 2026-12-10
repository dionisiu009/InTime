<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import ConfirmClearModal from './ConfirmClearModal.svelte';

  interface Props {
    dateLabel: string;
    initialStartMin?: number | null;
    initialEndMin?: number | null;
    onChange: (range: { startMin: number; endMin: number }) => void;
    onClear: () => void;
    onClose: () => void;
  }

  let {
    dateLabel,
    initialStartMin = 17 * 60,
    initialEndMin = 18 * 60,
    onChange,
    onClear,
    onClose,
  }: Props = $props();

  const HOUR_HEIGHT = 40; // px per hour
  const PX_PER_MIN = HOUR_HEIGHT / 60;
  const DURATION_STEPS = [15, 30, 45, 60, 75, 90, 105, 120, 150, 180, 210, 240];

  let startMin = $state(untrack(() => initialStartMin ?? 17 * 60));
  let endMin = $state(
    untrack(() => {
      const s = initialStartMin ?? 17 * 60;
      const e = initialEndMin ?? s + 60;
      return Math.min(1440, Math.max(s + 15, e));
    }),
  );

  let showConfirmClear = $state(false);
  let timelineEl = $state<HTMLDivElement | null>(null);

  const durationMin = $derived(Math.max(15, endMin - startMin));

  function closestDurIdx(dur: number): number {
    let best = 3;
    let bestDiff = Infinity;
    for (let i = 0; i < DURATION_STEPS.length; i++) {
      const d = Math.abs(DURATION_STEPS[i] - dur);
      if (d < bestDiff) {
        bestDiff = d;
        best = i;
      }
    }
    return best;
  }

  const durIdx = $derived(closestDurIdx(durationMin));

  function currentNowMinutes(): number {
    const d = new Date();
    return d.getHours() * 60 + d.getMinutes();
  }
  let nowMin = $state(currentNowMinutes());

  onMount(() => {
    if (timelineEl) {
      const targetScroll = Math.max(0, (startMin - 180) * PX_PER_MIN);
      timelineEl.scrollTop = targetScroll;
    }
    const timer = setInterval(() => {
      nowMin = currentNowMinutes();
    }, 30_000);
    return () => clearInterval(timer);
  });

  function fmtTime(min: number): string {
    const clamped = Math.min(1439, Math.max(0, min));
    const h = Math.floor(clamped / 60);
    const m = clamped % 60;
    return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`;
  }

  function fmtDur(min: number): string {
    const h = Math.floor(min / 60);
    const m = min % 60;
    const hWord = i18n.t('duration_modal.hour_short');
    const mWord = i18n.t('duration_modal.min_short');
    if (h > 0 && m > 0) return `${h} ${hWord} ${m} ${mWord}`;
    if (h > 0) return `${h} ${hWord}`;
    return `${m} ${mWord}`;
  }

  function commitRange(nextStart: number, nextEnd: number) {
    const s = Math.min(1425, Math.max(0, Math.round(nextStart / 15) * 15));
    const e = Math.min(1440, Math.max(s + 15, Math.round(nextEnd / 15) * 15));
    startMin = s;
    endMin = e;
    onChange({ startMin: s, endMin: e });
  }

  // Timeline drag handling ('move' | 'top' | 'bottom')
  let dragKind: 'move' | 'top' | 'bottom' | null = null;
  let dragOriginY = 0;
  let baseStart = 0;
  let baseEnd = 0;

  function beginTimelineDrag(e: PointerEvent, kind: 'move' | 'top' | 'bottom') {
    e.stopPropagation();
    dragKind = kind;
    dragOriginY = e.clientY;
    baseStart = startMin;
    baseEnd = endMin;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function moveTimelineDrag(e: PointerEvent) {
    if (!dragKind) return;
    const deltaMin = Math.round((e.clientY - dragOriginY) / PX_PER_MIN / 15) * 15;
    if (dragKind === 'move') {
      const span = baseEnd - baseStart;
      const nextStart = Math.min(1440 - span, Math.max(0, baseStart + deltaMin));
      commitRange(nextStart, nextStart + span);
    } else if (dragKind === 'top') {
      const nextStart = Math.min(baseEnd - 15, Math.max(0, baseStart + deltaMin));
      commitRange(nextStart, baseEnd);
    } else {
      const nextEnd = Math.min(1440, Math.max(baseStart + 15, baseEnd + deltaMin));
      commitRange(baseStart, nextEnd);
    }
  }

  function endTimelineDrag() {
    dragKind = null;
  }

  // Horizontal duration ruler drag handling
  let rulerDragging = false;
  let rulerStartX = 0;
  let rulerBaseIdx = 0;

  function setDurationByIdx(idx: number) {
    const clamped = Math.min(DURATION_STEPS.length - 1, Math.max(0, idx));
    const dur = DURATION_STEPS[clamped];
    const nextEnd = Math.min(1440, startMin + dur);
    commitRange(startMin, nextEnd);
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="fixed inset-0 z-[80] bg-black/75 flex items-center justify-center p-4" onclick={onClose}>
  <div
    class="w-full max-w-[360px] max-h-[88vh] rounded-[22px] bg-[#161616] border border-[var(--border-default)] p-4 animate-modal-pop shadow-2xl flex flex-col gap-3"
    onclick={(e) => e.stopPropagation()}
  >
    <!-- Header -->
    <div class="flex items-center gap-2 text-[15px] font-semibold text-[var(--text-primary)]">
      <UI_ICONS.Clock size={17} class="text-[var(--accent)] shrink-0" />
      <span class="capitalize">{dateLabel}</span>
    </div>

    <!-- Scrollable Timeline -->
    <div
      bind:this={timelineEl}
      class="relative h-64 overflow-y-auto pr-1 select-none"
    >
      <div class="relative w-full" style="height: {24 * HOUR_HEIGHT}px;">
        {#each Array.from({ length: 24 }, (_, h) => h) as h (h)}
          <div
            class="absolute left-0 right-0 flex items-start pointer-events-none"
            style="top: {h * HOUR_HEIGHT}px;"
          >
            <span class="w-8 text-[11px] font-mono-num text-[#6E6E73] -mt-1.5">
              {String(h).padStart(2, '0')}
            </span>
            <div class="flex-1 border-t border-[#262628]"></div>
          </div>
        {/each}

        <!-- Red real-time current-clock marker -->
        <div
          class="absolute left-8 right-0 flex items-center pointer-events-none z-10"
          style="top: {nowMin * PX_PER_MIN}px;"
        >
          <span class="h-2 w-2 rounded-full bg-[#EF4444] -ml-1"></span>
          <div class="flex-1 h-[1.5px] bg-[#EF4444]/85"></div>
        </div>

        <!-- Interactive Orange Time Block -->
        <div
          class="absolute left-9 right-1 rounded-[10px] bg-[var(--accent)] text-black px-3 py-1.5 z-20 cursor-grab active:cursor-grabbing touch-none shadow-lg flex flex-col justify-center"
          style="top: {startMin * PX_PER_MIN}px; height: {Math.max(24, durationMin * PX_PER_MIN)}px;"
          onpointerdown={(e) => beginTimelineDrag(e, 'move')}
          onpointermove={moveTimelineDrag}
          onpointerup={endTimelineDrag}
          onpointercancel={endTimelineDrag}
        >
          <!-- Top resize handle dot -->
          <span
            class="absolute left-4 -top-1.5 h-3 w-3 rounded-full bg-black border-2 border-white cursor-ns-resize touch-none"
            onpointerdown={(e) => beginTimelineDrag(e, 'top')}
            onpointermove={moveTimelineDrag}
            onpointerup={endTimelineDrag}
            onpointercancel={endTimelineDrag}
          ></span>

          <div class="font-mono-num text-[12.5px] font-bold leading-tight">
            {fmtTime(startMin)} - {fmtTime(endMin)}
          </div>
          {#if durationMin >= 45}
            <div class="text-[11px] font-medium opacity-85">
              {fmtDur(durationMin)}
            </div>
          {/if}

          <!-- Bottom resize handle dot -->
          <span
            class="absolute right-4 -bottom-1.5 h-3 w-3 rounded-full bg-black border-2 border-white cursor-ns-resize touch-none"
            onpointerdown={(e) => beginTimelineDrag(e, 'bottom')}
            onpointermove={moveTimelineDrag}
            onpointerup={endTimelineDrag}
            onpointercancel={endTimelineDrag}
          ></span>
        </div>
      </div>
    </div>

    <!-- Bottom Ruler Card -->
    <div class="rounded-[16px] bg-[#101010] border border-[var(--border-default)] p-3 flex flex-col gap-2">
      <div class="text-center text-[13px]">
        <span class="text-[#8E8E93]">{i18n.t('date_sheet.duration_label')}: </span>
        <span class="font-semibold text-[var(--accent)]">{fmtDur(durationMin)}</span>
      </div>

      <div
        role="slider"
        tabindex="0"
        aria-label={i18n.t('date_sheet.duration_label')}
        aria-valuemin={15}
        aria-valuemax={240}
        aria-valuenow={durationMin}
        class="relative h-10 w-full overflow-hidden select-none touch-none cursor-ew-resize"
        onpointerdown={(e) => {
          rulerDragging = true;
          rulerStartX = e.clientX;
          rulerBaseIdx = durIdx;
          (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
        }}
        onpointermove={(e) => {
          if (!rulerDragging) return;
          const delta = Math.round((rulerStartX - e.clientX) / 22);
          setDurationByIdx(rulerBaseIdx + delta);
        }}
        onpointerup={() => (rulerDragging = false)}
        onpointercancel={() => (rulerDragging = false)}
        onwheel={(e) => {
          e.preventDefault();
          const dir = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
          if (Math.abs(dir) < 4) return;
          setDurationByIdx(durIdx + (dir > 0 ? 1 : -1));
        }}
      >
        <div
          class="absolute top-0 bottom-0 left-1/2 transition-transform duration-150 ease-out"
          style="transform: translateX({-(durIdx * 22)}px);"
        >
          {#each DURATION_STEPS as stepVal, idx (stepVal)}
            {@const isCenter = idx === durIdx}
            <button
              type="button"
              aria-label={fmtDur(stepVal)}
              onclick={() => setDurationByIdx(idx)}
              class="absolute top-1/2 -translate-x-1/2 -translate-y-1/2 w-5 h-10 flex items-center justify-center"
              style="left: {idx * 22}px;"
            >
              <span
                class="rounded-full transition-all duration-150 {isCenter
                  ? 'w-[2.5px] h-8 bg-[var(--accent)]'
                  : idx < durIdx
                    ? 'w-[1.5px] h-4 bg-[var(--accent)]/85'
                    : 'w-[1.5px] h-4 bg-[#48484A]'}"
              ></span>
            </button>
          {/each}
        </div>
      </div>
    </div>

    <!-- Footer: Очистить / Готово -->
    <div class="flex items-center justify-between pt-1">
      <button
        type="button"
        onclick={() => (showConfirmClear = true)}
        class="text-[13.5px] font-medium text-[#EF4444] hover:underline py-1"
      >
        {i18n.t('common.clear')}
      </button>
      <button
        type="button"
        onclick={onClose}
        class="text-[13.5px] font-semibold text-[var(--accent)] hover:brightness-110 py-1 px-2"
      >
        {i18n.t('common.done')}
      </button>
    </div>
  </div>
</div>

{#if showConfirmClear}
  <ConfirmClearModal
    onCancel={() => (showConfirmClear = false)}
    onConfirm={() => {
      showConfirmClear = false;
      onClear();
    }}
  />
{/if}
