<script lang="ts">
  import { onMount } from 'svelte';
  import type { EnergyKind, ObjectCardDto, ScheduleSlotDto } from '$lib/domain/types';
  import { calculateEnergy, getEnergyMeta, formatEnergyDisplay } from '$lib/domain/energyLevels';
  import { normalizeSubtasks, countSubtasks } from '$lib/domain/taskProgress';
  import { computeTimelineLayout } from '$lib/domain/timelineLayout';
  import { appStore } from '$lib/application/appStore.svelte';
  import { schedulerStore } from '$lib/application/schedulerStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';
  import EnergyIcon from '$lib/presentation/common/EnergyIcon.svelte';

  interface Props {
    slots: ScheduleSlotDto[];
    onOpenObject: (objectId: string | null) => void;
  }

  let { slots, onOpenObject }: Props = $props();

  const HOUR_HEIGHT = 76; // tall enough so longer durations expand cleanly to fit more info
  const PX_PER_MIN = HOUR_HEIGHT / 60;

  function currentNowMinutes(): number {
    const d = new Date();
    return d.getHours() * 60 + d.getMinutes();
  }

  let nowMin = $state(currentNowMinutes());
  let selectedSlotId = $state<string | null>(null);
  let wakeExpanded = $state(false);
  let sleepExpanded = $state(false);
  let wakePreviewMin = $state<number | null>(null);
  let sleepPreviewMin = $state<number | null>(null);
  let activeSleepDrag = $state<'wake' | 'sleep' | null>(null);
  let sleepDragStartY = 0;
  let sleepDragBaseMin = 0;
  let sleepDragMoved = false;

  const wakeMin = $derived(wakePreviewMin ?? appStore.settings.sleepEndMin);
  const sleepMin = $derived(sleepPreviewMin ?? appStore.settings.sleepStartMin);
  const totalSleepMin = $derived.by(() => {
    const diff = 1440 - sleepMin + wakeMin;
    return diff > 1440 ? diff - 1440 : diff;
  });

  // Live preview state during drag/resize on the selected slot
  let isPointerDragging = $state(false);
  let dragSlotId = $state<string | null>(null);
  let dragKind = $state<'move' | 'top' | 'bottom' | null>(null);
  let dragStartY = 0;
  let dragBaseStart = 0;
  let dragBaseEnd = 0;
  let previewStart = $state<number | null>(null);
  let previewEnd = $state<number | null>(null);
  let movedDuringPointer = false;
  let lastTapKey = '';
  let lastTapTime = 0;
  const animateLayout = $derived(!isPointerDragging && activeSleepDrag === null);

  function slotKey(slot: ScheduleSlotDto): string {
    return slot.refId ?? slot.id;
  }

  onMount(() => {
    const timer = setInterval(() => {
      nowMin = currentNowMinutes();
    }, 30_000);
    return () => clearInterval(timer);
  });

  const nonSleepSlots = $derived(slots.filter((s) => s.slotType !== 'sleep'));

  const originMin = $derived(wakeExpanded ? 0 : wakeMin);
  const endMin = $derived(sleepExpanded ? 1440 : sleepMin);
  const totalHeightPx = $derived(Math.max(120, (endMin - originMin) * PX_PER_MIN));

  const visibleHours = $derived.by(() => {
    const firstH = Math.ceil(originMin / 60);
    const lastH = Math.floor(endMin / 60);
    const arr: number[] = [];
    for (let h = firstH; h <= lastH; h++) {
      arr.push(h);
    }
    return arr;
  });

  const layout = $derived.by(() =>
    computeTimelineLayout(nonSleepSlots.map((s) => ({ key: slotKey(s), ...effectiveTimes(s) }))),
  );
  const slotByKey = $derived(new Map(nonSleepSlots.map((s) => [slotKey(s), s])));

  const realGaps = $derived.by(() => {
    const ordered = layout.clusters;
    const gaps: Array<{ id: string; start: number; end: number; durMin: number }> = [];
    for (let i = 0; i < ordered.length - 1; i++) {
      const prev = ordered[i];
      const next = ordered[i + 1];
      const gStart = Math.max(prev.end, originMin);
      const gEnd = Math.min(next.start, endMin);
      const gapMin = gEnd - gStart;
      if (gapMin >= 10) {
        gaps.push({
          id: `${prev.id}__${next.id}`,
          start: gStart,
          end: gEnd,
          durMin: gapMin,
        });
      }
    }
    return gaps;
  });

  function fmtSleepDuration(min: number): string {
    const h = Math.floor(min / 60);
    const m = min % 60;
    if (h > 0 && m > 0) return `${h}${i18n.t('scheduler.unit_h')} ${m}${i18n.t('scheduler.unit_m')}`;
    if (h > 0) return `${h}${i18n.t('scheduler.unit_h')}`;
    return `${m}${i18n.t('scheduler.unit_m')}`;
  }

  function fmtTime(min: number): string {
    const c = Math.min(1439, Math.max(0, Math.round(min)));
    const h = Math.floor(c / 60);
    const m = c % 60;
    return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`;
  }

  function colorForEffort(kind: EnergyKind): string {
    return getEnergyMeta(kind).color;
  }

  const DONE_HATCH_BG =
    'repeating-linear-gradient(-45deg, rgba(90, 90, 96, 0.45) 0px, rgba(90, 90, 96, 0.45) 1.5px, transparent 1.5px, transparent 8.5px)';

  function resolveObject(slot: ScheduleSlotDto): ObjectCardDto | null {
    if (!slot.refId) return null;
    return workspaceStore.allObjects.find((o) => o.id === slot.refId) ?? null;
  }

  function isSlotDone(obj: ObjectCardDto | null): boolean {
    if (!obj) return false;
    if (obj.type === 'task' && obj.task) return obj.task.status === 'done';
    return Boolean(obj.metadata?.completed);
  }

  async function toggleSlotDone(e: MouseEvent, obj: ObjectCardDto | null) {
    e.stopPropagation();
    if (!obj) return;
    if (obj.type === 'task' && obj.task) {
      const next = obj.task.status === 'done' ? 'todo' : 'done';
      await workspaceStore.setTaskStatus(obj.id, next);
      return;
    }
    const nextCompleted = !Boolean(obj.metadata?.completed);
    await workspaceStore.updateObject({
      id: obj.id,
      metadata: { ...(obj.metadata ?? {}), completed: nextCompleted },
    });
  }

  function resolveSubtaskCounts(obj: ObjectCardDto | null): { done: number; total: number } | null {
    if (!obj) return null;
    const tree = normalizeSubtasks(obj.metadata?.subtasks);
    if (tree.length > 0) return countSubtasks(tree);
    const done = typeof obj.metadata?.subtasksDone === 'number' ? obj.metadata.subtasksDone : null;
    const total = typeof obj.metadata?.subtasksTotal === 'number' ? obj.metadata.subtasksTotal : null;
    if (total !== null && total > 0) return { done: done ?? 0, total };
    return null;
  }

  function resolveChildCount(obj: ObjectCardDto | null): number {
    if (!obj) return 0;
    return workspaceStore.allObjects.filter((o) => o.parentObjectId === obj.id).length;
  }

  function effectiveTimes(slot: ScheduleSlotDto): { start: number; end: number } {
    if (dragSlotId === slotKey(slot) && previewStart !== null && previewEnd !== null) {
      return { start: previewStart, end: previewEnd };
    }
    return { start: slot.startMinute, end: slot.endMinute };
  }

  function beginDrag(e: PointerEvent, slot: ScheduleSlotDto, kind: 'move' | 'top' | 'bottom') {
    if (!slot.refId) return;
    const key = slotKey(slot);
    if (kind === 'move' && selectedSlotId !== key) return;
    e.stopPropagation();
    isPointerDragging = true;
    dragSlotId = key;
    dragKind = kind;
    dragStartY = e.clientY;
    dragBaseStart = slot.startMinute;
    dragBaseEnd = slot.endMinute;
    previewStart = slot.startMinute;
    previewEnd = slot.endMinute;
    movedDuringPointer = false;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function moveDrag(e: PointerEvent) {
    if (!isPointerDragging || !dragSlotId || !dragKind) return;
    const dy = e.clientY - dragStartY;
    if (Math.abs(dy) > 3) movedDuringPointer = true;
    const deltaMin = Math.round(dy / PX_PER_MIN / 5) * 5;
    if (dragKind === 'move') {
      const span = dragBaseEnd - dragBaseStart;
      const s = Math.min(1440 - span, Math.max(0, dragBaseStart + deltaMin));
      previewStart = s;
      previewEnd = s + span;
    } else if (dragKind === 'top') {
      const s = Math.min(dragBaseEnd - 5, Math.max(0, dragBaseStart + deltaMin));
      previewStart = s;
      previewEnd = dragBaseEnd;
    } else {
      const en = Math.min(1440, Math.max(dragBaseStart + 5, dragBaseEnd + deltaMin));
      previewStart = dragBaseStart;
      previewEnd = en;
    }
  }

  async function finishDrag(slot: ScheduleSlotDto) {
    const key = slotKey(slot);
    if (!isPointerDragging || dragSlotId !== key) return;
    isPointerDragging = false;
    const nextStart = previewStart;
    const nextEnd = previewEnd;
    const wasMoved = movedDuringPointer;

    if (
      !wasMoved ||
      nextStart === null ||
      nextEnd === null ||
      !slot.refId ||
      (nextStart === slot.startMinute && nextEnd === slot.endMinute)
    ) {
      dragSlotId = null;
      dragKind = null;
      previewStart = null;
      previewEnd = null;
      return;
    }

    // Pin dropped slot optimistically in place without touching any other task on the timeline
    schedulerStore.previewSlotChange(
      slot.refId,
      nextStart,
      nextEnd,
      appStore.settings.dailyEnergyBudget,
    );

    try {
      const now = new Date();
      const dayStartTs = Math.floor(
        new Date(now.getFullYear(), now.getMonth(), now.getDate(), 0, 0, 0).getTime() / 1000,
      );
      const dur = Math.max(5, nextEnd - nextStart);
      const energyValue = calculateEnergy(dur, slot.energyKind).signed;
      await workspaceStore.updateObject({
        id: slot.refId,
        deadlineTs: dayStartTs + nextStart * 60,
        scheduledStartTs: dayStartTs + nextStart * 60,
        scheduledEndTs: dayStartTs + nextEnd * 60,
        durationMin: dur,
        energyValue,
        isAllDay: false,
        hasFixedTime: true,
      });
    } finally {
      if (!isPointerDragging && dragSlotId === key) {
        dragSlotId = null;
        dragKind = null;
        previewStart = null;
        previewEnd = null;
      }
    }
  }

  function beginSleepDrag(e: PointerEvent, kind: 'wake' | 'sleep') {
    e.stopPropagation();
    activeSleepDrag = kind;
    sleepDragStartY = e.clientY;
    sleepDragBaseMin = kind === 'wake' ? wakeMin : sleepMin;
    sleepDragMoved = false;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function moveSleepDrag(e: PointerEvent) {
    if (!activeSleepDrag) return;
    if (Math.abs(e.clientY - sleepDragStartY) > 4) {
      sleepDragMoved = true;
    }
    const deltaMin = Math.round((e.clientY - sleepDragStartY) / PX_PER_MIN / 5) * 5;
    if (activeSleepDrag === 'wake') {
      wakePreviewMin = Math.min(13 * 60, Math.max(60, sleepDragBaseMin + deltaMin));
    } else {
      sleepPreviewMin = Math.min(23 * 60 + 55, Math.max(18 * 60, sleepDragBaseMin + deltaMin));
    }
  }

  async function finishSleepDrag(kind: 'wake' | 'sleep') {
    if (activeSleepDrag !== kind) return;
    const wasMoved = sleepDragMoved;
    const val = kind === 'wake' ? wakePreviewMin : sleepPreviewMin;
    activeSleepDrag = null;
    sleepDragMoved = false;

    if (!wasMoved) {
      if (kind === 'wake') {
        wakeExpanded = false;
        wakePreviewMin = null;
      } else {
        sleepExpanded = false;
        sleepPreviewMin = null;
      }
      return;
    }

    if (val !== null) {
      const patch = kind === 'wake' ? { sleepEndMin: val } : { sleepStartMin: val };
      appStore.settings = { ...appStore.settings, ...patch };
      if (kind === 'wake') wakePreviewMin = null;
      else sleepPreviewMin = null;
      await appStore.saveSettings(patch);
    }
  }
</script>

<!-- Vertical duration stacked digits-only display for narrow right gutter (60m = 60, >60m = H/MM) -->
{#snippet verticalDuration(totalMin: number, colorClass = '', customColor?: string)}
  {@const hours = Math.floor(totalMin / 60)}
  {@const mins = totalMin % 60}
  <div
    class="flex flex-col items-center justify-center leading-none font-mono-num {colorClass}"
    style={customColor ? `color: ${customColor};` : undefined}
  >
    {#if totalMin > 60}
      <span class="font-semibold text-[10.5px]">{hours}</span>
      <span class="text-[9.5px] opacity-70">{String(mins).padStart(2, '0')}</span>
    {:else}
      <span class="font-semibold text-[10px]">{totalMin}</span>
    {/if}
  </div>
{/snippet}

<!-- Shared leading completion checkbox + object/type icon before title -->
{#snippet slotLeadingControls(obj: ObjectCardDto | null, col: string, done: boolean, iconSize: number)}
  <button
    type="button"
    onpointerdown={(e) => e.stopPropagation()}
    onclick={(e) => void toggleSlotDone(e, obj)}
    aria-label="Toggle completed"
    class="mt-0.5 h-4 w-4 rounded-[4px] border-[1.6px] flex items-center justify-center shrink-0 transition-colors"
    style="border-color: {col}; background-color: transparent;"
  >
    {#if done}
      <UI_ICONS.Check size={11} strokeWidth={2.8} color={col} />
    {/if}
  </button>
  {#if obj?.customIcon}
    <AppIcon name={obj.customIcon} size={iconSize} color={col} class="mt-0.5 shrink-0" />
  {:else if obj && obj.type !== 'task'}
    <AppIcon fallbackType={obj.type} size={iconSize} color={col} class="mt-0.5 shrink-0" />
  {/if}
{/snippet}

<!-- Shared centered handle pill with ^ ••••• v logo -->
{#snippet dividerPill(label: string, timeMin: number, active: boolean)}
  <span
    class="mx-2 px-2.5 py-0.5 flex items-center gap-2 rounded-full bg-black transition-colors {active
      ? 'text-[var(--accent)]'
      : 'text-[#8E8E93] hover:text-[var(--text-primary)]'}"
  >
    <svg viewBox="0 0 28 24" class="w-5 h-4 shrink-0" fill="none" aria-hidden="true">
      <polyline
        points="9,7.5 14,3 19,7.5"
        stroke="currentColor"
        stroke-width="1.8"
        stroke-linecap="round"
        stroke-linejoin="round"
      />
      <circle cx="4" cy="12" r="1.25" fill="currentColor" />
      <circle cx="9" cy="12" r="1.25" fill="currentColor" />
      <circle cx="14" cy="12" r="1.25" fill="currentColor" />
      <circle cx="19" cy="12" r="1.25" fill="currentColor" />
      <circle cx="24" cy="12" r="1.25" fill="currentColor" />
      <polyline
        points="9,16.5 14,21 19,16.5"
        stroke="currentColor"
        stroke-width="1.8"
        stroke-linecap="round"
        stroke-linejoin="round"
      />
    </svg>
    <span class="text-[11px] font-medium">{label}</span>
    <span class="text-[11px] font-mono-num font-semibold {active ? 'text-[var(--accent)]' : 'text-[#A1A1AA]'}">
      {fmtTime(timeMin)}
    </span>
  </span>
{/snippet}

<!-- Transparent Interactive Vertical Timeline (no card background!) -->
<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="relative w-full select-none my-3"
  style="height: {totalHeightPx}px;"
  onclick={() => (selectedSlotId = null)}
>
  <!-- Hour grid lines ending before the narrow right duration gutter -->
  {#each visibleHours as h (h)}
    {@const topPx = (h * 60 - originMin) * PX_PER_MIN}
    <div
      class="absolute left-0 right-9 flex items-start pointer-events-none z-0"
      style="top: {topPx}px;"
    >
      <span class="w-11 text-[10.5px] font-mono-num text-[#6E6E73] -mt-1.5">
        {String(h).padStart(2, '0')}:00
      </span>
      <div class="flex-1 border-t border-white/[0.06]"></div>
    </div>
  {/each}

  <!-- Wake-Up line (top=0 when collapsed, top=wakeMin when expanded; stretches full width to right-0) -->
  {#if wakeExpanded}
    <div
      role="slider"
      tabindex="0"
      aria-label={i18n.t('scheduler.wake_time')}
      aria-valuemin={60}
      aria-valuemax={780}
      aria-valuenow={wakeMin}
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => {
        if (e.key === 'Enter' || e.key === ' ') {
          e.preventDefault();
          wakeExpanded = false;
        }
      }}
      onpointerdown={(e) => beginSleepDrag(e, 'wake')}
      onpointermove={moveSleepDrag}
      onpointerup={() => void finishSleepDrag('wake')}
      onpointercancel={() => void finishSleepDrag('wake')}
      class="absolute left-11 right-0 -translate-y-1/2 z-30 flex items-center touch-none cursor-ns-resize"
      style="top: {(wakeMin - originMin) * PX_PER_MIN}px;"
    >
      <div class="flex-1 h-px {activeSleepDrag === 'wake' ? 'bg-[var(--accent)]' : 'bg-[#3A3A3C]'}"></div>
      {@render dividerPill(i18n.t('scheduler.wake_time'), wakeMin, activeSleepDrag === 'wake')}
      <div class="flex-1 h-px {activeSleepDrag === 'wake' ? 'bg-[var(--accent)]' : 'bg-[#3A3A3C]'}"></div>
    </div>
  {:else}
    <button
      type="button"
      onclick={(e) => {
        e.stopPropagation();
        wakeExpanded = true;
      }}
      aria-expanded="false"
      aria-label={i18n.t('scheduler.wake_time')}
      class="absolute left-11 right-0 -translate-y-1/2 z-30 flex items-center cursor-pointer"
      style="top: 0px;"
    >
      <div class="flex-1 h-px bg-[#3A3A3C]"></div>
      {@render dividerPill(i18n.t('scheduler.wake_time'), wakeMin, false)}
      <div class="flex-1 h-px bg-[#3A3A3C]"></div>
    </button>
  {/if}

  <!-- Red real-time current-clock line (fixed to wall-clock nowMin, ending at right-9) -->
  {#if nowMin >= originMin && nowMin <= endMin}
    <div
      class="absolute left-10 right-9 flex items-center pointer-events-none z-[25]"
      style="top: {(nowMin - originMin) * PX_PER_MIN}px;"
    >
      <span class="h-2 w-2 rounded-full bg-[#EF4444] -ml-1"></span>
      <div class="flex-1 h-[1.5px] bg-[#EF4444]/85"></div>
    </div>
  {/if}

  <!-- Right-gutter durations rendered per connected cluster (prevents collision on overlapping blocks) -->
  {#each layout.clusters as cluster (cluster.id)}
    {@const visStart = Math.max(cluster.start, originMin)}
    {@const visEnd = Math.min(cluster.end, endMin)}
    {#if visEnd > visStart}
      {@const visDurMin = visEnd - visStart}
      {@const topPx = (visStart - originMin) * PX_PER_MIN}
      {@const heightPx = Math.max(24, visDurMin * PX_PER_MIN)}
      {@const singleSlot = cluster.keys.length === 1 ? slotByKey.get(cluster.keys[0]) : undefined}
      {@const gutterCol = singleSlot ? colorForEffort(singleSlot.energyKind) : '#A1A1AA'}
      <div
        class="absolute right-0 w-8 flex items-center justify-center pointer-events-none opacity-85 {animateLayout
          ? 'transition-[top,height] duration-200 ease-out'
          : 'transition-none'}"
        style="top: {topPx}px; height: {heightPx}px;"
      >
        {@render verticalDuration(visDurMin, '', gutterCol)}
      </div>
    {/if}
  {/each}

  <!-- Scheduled Task Blocks (side-by-side column overlap layout inside lane area; no own z-index so children stay below sleep curtains) -->
  <div class="absolute top-0 bottom-0 left-12 right-9 pointer-events-none">
    {#each nonSleepSlots as slot (slotKey(slot))}
      {@const key = slotKey(slot)}
      {@const times = effectiveTimes(slot)}
      {@const visStart = Math.max(times.start, originMin)}
      {@const visEnd = Math.min(times.end, endMin)}
      {#if visEnd > visStart}
        {@const pos = layout.placements.get(key) ?? {
          col: 0,
          colSpan: 1,
          totalCols: 1,
          leftPct: 0,
          widthPct: 100,
        }}
        {@const padL = pos.col > 0 ? 2 : 0}
        {@const padR = pos.col + pos.colSpan < pos.totalCols ? 2 : 0}
        {@const isNarrow = pos.totalCols > 1 && pos.colSpan < pos.totalCols}
        {@const clippedTop = times.start < originMin}
        {@const clippedBottom = times.end > endMin}
        {@const visDurMin = visEnd - visStart}
        {@const topPx = (visStart - originMin) * PX_PER_MIN}
        {@const heightPx = Math.max(24, visDurMin * PX_PER_MIN)}
        {@const radiusClass =
          clippedTop && clippedBottom
            ? 'rounded-none'
            : clippedTop
              ? 'rounded-t-none rounded-b-[12px]'
              : clippedBottom
                ? 'rounded-t-[12px] rounded-b-none'
                : 'rounded-[12px]'}
        {@const edgeBorderStyle = `${clippedTop ? 'border-top-width: 0;' : ''}${clippedBottom ? 'border-bottom-width: 0;' : ''}`}
        {@const obj = resolveObject(slot)}
        {@const done = isSlotDone(obj)}
        {@const col = colorForEffort(slot.energyKind)}
        {@const isSelected = selectedSlotId === key}
        {@const subCounts = resolveSubtaskCounts(obj)}
        {@const childCount = resolveChildCount(obj)}
        {@const pomoStr = typeof obj?.metadata?.pomodoroSessions === 'string' ? obj.metadata.pomodoroSessions : ''}

        <!-- Interactive Object Card on Timeline -->
        <div
          role="button"
          tabindex="0"
          onclick={(e) => {
            e.stopPropagation();
            if (movedDuringPointer) {
              movedDuringPointer = false;
              return;
            }
            const now = performance.now();
            if (lastTapKey === key && now - lastTapTime < 380) {
              lastTapKey = '';
              lastTapTime = 0;
              onOpenObject(slot.refId);
              return;
            }
            lastTapKey = key;
            lastTapTime = now;
            selectedSlotId = isSelected ? null : key;
          }}
          onkeydown={(e) => {
            if (e.key === 'Enter') onOpenObject(slot.refId);
          }}
          onpointerdown={(e) => beginDrag(e, slot, 'move')}
          onpointermove={moveDrag}
          onpointerup={() => void finishDrag(slot)}
          onpointercancel={() => void finishDrag(slot)}
          class="pointer-events-auto absolute {radiusClass} px-2.5 py-1.5 flex flex-col justify-between overflow-visible touch-none {animateLayout
            ? 'transition-[top,height,left,width,background-color,border-color] duration-200 ease-out'
            : 'transition-none'} {isSelected
            ? 'z-[15] cursor-grab active:cursor-grabbing ring-1'
            : 'z-10 cursor-pointer hover:brightness-115'}"
          style="left: calc({pos.leftPct}% + {padL}px); width: calc({pos.widthPct}% - {padL + padR}px); top: {topPx}px; min-height: {heightPx}px; height: {heightPx}px; background-color: color-mix(in srgb, {col} {done ? '10%' : '12%'}, #050505); {done ? `background-image: ${DONE_HATCH_BG};` : ''} border: 1.25px solid color-mix(in srgb, {col} {done ? (isSelected ? '65%' : '35%') : isSelected ? '75%' : '42%'}, transparent); {edgeBorderStyle} {isSelected ? `--tw-ring-color: ${col};` : ''}"
        >
          <!-- Resize Handles ONLY shown after tapping the block once and unclipped on that edge -->
          {#if isSelected && slot.refId && !clippedTop}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <span
              aria-label="Resize start"
              class="absolute left-5 -top-1.5 h-3.5 w-3.5 rounded-full bg-[#121212] border-2 cursor-ns-resize touch-none shadow z-40"
              style="border-color: {col};"
              onpointerdown={(e) => beginDrag(e, slot, 'top')}
              onpointermove={moveDrag}
              onpointerup={() => void finishDrag(slot)}
              onpointercancel={() => void finishDrag(slot)}
            ></span>
          {/if}
          {#if isSelected && slot.refId && !clippedBottom}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <span
              aria-label="Resize end"
              class="absolute right-5 -bottom-1.5 h-3.5 w-3.5 rounded-full bg-[#121212] border-2 cursor-ns-resize touch-none shadow z-40"
              style="border-color: {col};"
              onpointerdown={(e) => beginDrag(e, slot, 'bottom')}
              onpointermove={moveDrag}
              onpointerup={() => void finishDrag(slot)}
              onpointercancel={() => void finishDrag(slot)}
            ></span>
          {/if}

          <div class="flex flex-col gap-1 min-h-0 overflow-hidden transition-opacity {done ? 'opacity-60' : ''}">
            {#if isNarrow}
              <!-- Stacked narrow column header: Row 1 checkbox + icon + title + effort, Row 2 time -->
              <div class="flex flex-col gap-0.5 min-w-0">
                <div class="flex items-start justify-between gap-1 min-w-0">
                  <div class="flex items-start gap-1.5 min-w-0 flex-1">
                    {@render slotLeadingControls(obj, col, done, 13)}
                    <span class="text-[12px] font-medium text-[var(--text-primary)] whitespace-normal break-words leading-snug line-clamp-2">
                      {slot.title || i18n.t('task_editor.untitled')}
                    </span>
                  </div>
                  {#if slot.energyKind !== 'neutral' || slot.energyDelta !== 0}
                    <span class="inline-flex items-center gap-0.5 shrink-0 text-[10px] font-mono-num" style="color: {col};">
                      <EnergyIcon kind={slot.energyKind} active size={11} />
                      {#if slot.energyDelta !== 0}
                        <span class="font-semibold">{formatEnergyDisplay(slot.energyDelta)}</span>
                      {/if}
                    </span>
                  {/if}
                </div>
                <span class="text-[10.5px] font-mono-num text-[#A1A1AA] pl-5.5">
                  {fmtTime(times.start)}–{fmtTime(times.end)}
                </span>
              </div>
            {:else}
              <!-- Full-width Row 1: checkbox + icon + wrapping title + time + energy -->
              <div class="flex items-start justify-between gap-2 min-w-0">
                <div class="flex items-start gap-2 min-w-0 flex-1">
                  {@render slotLeadingControls(obj, col, done, 14)}

                  <span class="text-[12.5px] font-medium text-[var(--text-primary)] whitespace-normal break-words leading-snug">
                    {slot.title || i18n.t('task_editor.untitled')}
                  </span>
                </div>

                <div class="flex items-center gap-2 shrink-0 text-[11px] font-mono-num">
                  <span class="text-[#8E8E93]">
                    {fmtTime(times.start)}–{fmtTime(times.end)}
                  </span>
                  {#if slot.energyKind !== 'neutral' || slot.energyDelta !== 0}
                    <span class="inline-flex items-center gap-1" style="color: {col};">
                      <EnergyIcon kind={slot.energyKind} active size={12} />
                      {#if slot.energyDelta !== 0}
                        <span class="font-semibold">{formatEnergyDisplay(slot.energyDelta)}</span>
                      {/if}
                    </span>
                  {/if}
                </div>
              </div>
            {/if}

            <!-- Medium+ Density (visible height >= 45m): subtasks, pomodoros, nested children, reminders & tags -->
            {#if visDurMin >= 45 && obj}
              <div class="flex flex-wrap items-center gap-2 text-[10.5px] text-[#A1A1AA]">
                {#if subCounts}
                  <span class="inline-flex items-center gap-1 font-mono-num">
                    <UI_ICONS.ListChecks size={11} />
                    <span>{subCounts.done}/{subCounts.total}</span>
                  </span>
                {/if}
                {#if pomoStr}
                  <span class="font-mono-num">{pomoStr}</span>
                {/if}
                {#if childCount > 0}
                  <span class="inline-flex items-center gap-1 font-mono-num">
                    <UI_ICONS.Layers size={11} />
                    <span>{childCount}</span>
                  </span>
                {/if}
                {#if obj.reminders.length > 0}
                  <span class="inline-flex items-center gap-0.5 font-mono-num">
                    <UI_ICONS.Bell size={11} />
                    <span>{obj.reminders.length}</span>
                  </span>
                {/if}
                {#each obj.tags.slice(0, 3) as tg (tg.id)}
                  <span
                    class="rounded px-1.5 py-0.25 text-[10px]"
                    style="background-color: color-mix(in srgb, {tg.color ?? col} 18%, #000); color: {tg.color ?? col};"
                  >
                    #{tg.name}
                  </span>
                {/each}
              </div>
            {/if}

            <!-- Tall Density (visible height >= 60m): Description + Progress bar -->
            {#if visDurMin >= 60 && obj}
              {#if obj.description}
                <p class="text-[11px] text-[#8E8E93] leading-snug {visDurMin >= 90 ? 'line-clamp-3' : 'line-clamp-1'}">
                  {obj.description}
                </p>
              {/if}
              {#if obj.progressPct !== null}
                <div class="flex items-center gap-2 pt-0.5">
                  <div class="flex-1 h-1 rounded-full bg-white/10 overflow-hidden">
                    <div
                      class="h-full rounded-full"
                      style="width: {Math.min(100, Math.max(0, obj.progressPct))}%; background-color: {col};"
                    ></div>
                  </div>
                  <span class="text-[10px] font-mono-num text-[#8E8E93]">
                    {Math.round(obj.progressPct)}%
                  </span>
                </div>
              {/if}
            {/if}
          </div>
        </div>
      {/if}
    {/each}
  </div>

  <!-- Real inter-block gaps rendered vertically (digits-only) in narrow right gutter -->
  {#each realGaps as gap (gap.id)}
    <div
      class="absolute right-0 w-8 flex items-center justify-center pointer-events-none {animateLayout
        ? 'transition-[top,height] duration-200 ease-out'
        : 'transition-none'}"
      style="top: {(gap.start - originMin) * PX_PER_MIN}px; height: {gap.durMin * PX_PER_MIN}px;"
    >
      {#if gap.durMin >= 15}
        {@render verticalDuration(gap.durMin, 'text-[#6E6E73]')}
      {:else}
        <span class="font-mono-num text-[9px] text-[#6E6E73] leading-none">
          {gap.durMin}
        </span>
      {/if}
    </div>
  {/each}

  <!-- Expanded Morning Sleep Curtain ABOVE task blocks (z-20 darkens overlapping blocks) -->
  {#if wakeExpanded}
    {@const wakeZoneHeight = Math.max(0, (wakeMin - originMin) * PX_PER_MIN)}
    <div
      class="absolute left-12 right-9 rounded-t-[10px] pointer-events-none z-20 flex items-center justify-center"
      style="top: 0px; height: {wakeZoneHeight}px; background-color: rgba(12, 12, 14, 0.62);"
    >
      {#if wakeZoneHeight >= 28}
        <span class="text-[11px] font-mono-num text-[#8E8E93]">
          {i18n.t('scheduler.sleep_block')} · {fmtTime(sleepMin)}–{fmtTime(wakeMin)} · {fmtSleepDuration(totalSleepMin)}
        </span>
      {/if}
    </div>
    <div
      class="absolute right-0 w-8 flex items-center justify-center pointer-events-none z-20"
      style="top: 0px; height: {Math.max(24, wakeZoneHeight)}px;"
    >
      {@render verticalDuration(wakeMin, 'text-[#8E8E93]')}
    </div>
  {/if}

  <!-- Expanded Evening Sleep Curtain ABOVE task blocks (z-20 darkens overlapping blocks) -->
  {#if sleepExpanded}
    {@const sleepTop = (sleepMin - originMin) * PX_PER_MIN}
    {@const sleepZoneHeight = Math.max(0, (1440 - sleepMin) * PX_PER_MIN)}
    <div
      class="absolute left-12 right-9 rounded-b-[10px] pointer-events-none z-20 flex items-center justify-center"
      style="top: {sleepTop}px; height: {sleepZoneHeight}px; background-color: rgba(12, 12, 14, 0.62);"
    >
      {#if sleepZoneHeight >= 28}
        <span class="text-[11px] font-mono-num text-[#8E8E93]">
          {i18n.t('scheduler.sleep_block')} · {fmtTime(sleepMin)}–{fmtTime(wakeMin)} · {fmtSleepDuration(totalSleepMin)}
        </span>
      {/if}
    </div>
    <div
      class="absolute right-0 w-8 flex items-center justify-center pointer-events-none z-20"
      style="top: {sleepTop}px; height: {Math.max(24, sleepZoneHeight)}px;"
    >
      {@render verticalDuration(1440 - sleepMin, 'text-[#8E8E93]')}
    </div>
  {/if}

  <!-- Bedtime line (bottom when collapsed, draggable sleepMin when expanded; stretches full width to right-0) -->
  {#if sleepExpanded}
    <div
      role="slider"
      tabindex="0"
      aria-label={i18n.t('scheduler.sleep_time')}
      aria-valuemin={1080}
      aria-valuemax={1435}
      aria-valuenow={sleepMin}
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => {
        if (e.key === 'Enter' || e.key === ' ') {
          e.preventDefault();
          sleepExpanded = false;
        }
      }}
      onpointerdown={(e) => beginSleepDrag(e, 'sleep')}
      onpointermove={moveSleepDrag}
      onpointerup={() => void finishSleepDrag('sleep')}
      onpointercancel={() => void finishSleepDrag('sleep')}
      class="absolute left-11 right-0 -translate-y-1/2 z-30 flex items-center touch-none cursor-ns-resize"
      style="top: {(sleepMin - originMin) * PX_PER_MIN}px;"
    >
      <div class="flex-1 h-px {activeSleepDrag === 'sleep' ? 'bg-[var(--accent)]' : 'bg-[#3A3A3C]'}"></div>
      {@render dividerPill(i18n.t('scheduler.sleep_time'), sleepMin, activeSleepDrag === 'sleep')}
      <div class="flex-1 h-px {activeSleepDrag === 'sleep' ? 'bg-[var(--accent)]' : 'bg-[#3A3A3C]'}"></div>
    </div>
  {:else}
    <button
      type="button"
      onclick={(e) => {
        e.stopPropagation();
        sleepExpanded = true;
      }}
      aria-expanded="false"
      aria-label={i18n.t('scheduler.sleep_time')}
      class="absolute left-11 right-0 -translate-y-1/2 z-30 flex items-center cursor-pointer"
      style="top: {totalHeightPx}px;"
    >
      <div class="flex-1 h-px bg-[#3A3A3C]"></div>
      {@render dividerPill(i18n.t('scheduler.sleep_time'), sleepMin, false)}
      <div class="flex-1 h-px bg-[#3A3A3C]"></div>
    </button>
  {/if}
</div>
