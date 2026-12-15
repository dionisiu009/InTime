<script lang="ts">
  import { onMount } from 'svelte';
  import type { EnergyKind, ObjectCardDto, ScheduleSlotDto } from '$lib/domain/types';
  import { calculateEnergy, getEnergyMeta, formatEnergyDisplay } from '$lib/domain/energyLevels';
  import { normalizeSubtasks, countSubtasks } from '$lib/domain/taskProgress';
  import { getActiveProjectWindow } from '$lib/domain/projectSchedule';
  import { computeTimelineLayout, type TimelineColumnPlacement } from '$lib/domain/timelineLayout';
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
  const MIN_SLEEP_MIN = 30;
  const MORNING_RITUAL_MIN = 15;
  const MORNING_RITUAL_MAX = 60;
  const EVENING_RITUAL_MIN = 30;
  const EVENING_RITUAL_MAX = 90;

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
  let morningRitualPreview = $state<number | null>(null);
  let eveningRitualPreview = $state<number | null>(null);
  let activeSleepDrag = $state<'wake' | 'sleep' | 'morning_ritual' | 'evening_ritual' | null>(null);
  let sleepDragMode: 'shifted' | 'overnight' = 'overnight';
  let sleepDragStartY = 0;
  let sleepDragBaseMin = 0;
  let sleepDragBaseOtherMin = 0;
  let sleepDragMoved = false;

  const sleepHiddenToday = $derived(Boolean(appStore.settings.sleepHiddenToday));
  const wakeMin = $derived(wakePreviewMin ?? appStore.settings.sleepEndMin);
  const sleepMin = $derived(sleepPreviewMin ?? appStore.settings.sleepStartMin);
  const morningRitualMin = $derived(
    morningRitualPreview ?? Math.min(MORNING_RITUAL_MAX, Math.max(MORNING_RITUAL_MIN, appStore.settings.morningRitualMin ?? 45)),
  );
  const eveningRitualMin = $derived(
    eveningRitualPreview ?? Math.min(EVENING_RITUAL_MAX, Math.max(EVENING_RITUAL_MIN, appStore.settings.eveningRitualMin ?? 45)),
  );
  const isShiftedDaytimeSleep = $derived(sleepMin > 0 && sleepMin < wakeMin);
  const effectiveBedtimeEnd = $derived(sleepMin === 0 && !isShiftedDaytimeSleep ? 1440 : sleepMin);
  const totalSleepMin = $derived.by(() => {
    if (sleepMin === wakeMin) return 0;
    if (isShiftedDaytimeSleep) return wakeMin - sleepMin;
    return (1440 - effectiveBedtimeEnd) + wakeMin;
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

  const nonSleepSlots = $derived(
    slots.filter((s) => s.slotType !== 'sleep' && s.slotType !== 'project_container'),
  );

  const originMin = $derived(sleepHiddenToday || wakeExpanded || isShiftedDaytimeSleep ? 0 : wakeMin);
  const endMin = $derived(sleepHiddenToday || sleepExpanded || isShiftedDaytimeSleep ? 1440 : effectiveBedtimeEnd);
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

  const activeProjectContainers = $derived.by(() => {
    const now = new Date();
    const byProj = new Map<
      string,
      { id: string; projectId: string; title: string; color: string; startMinute: number; endMinute: number }
    >();
    for (const p of workspaceStore.projects) {
      if (!p.schedule) continue;
      const win = getActiveProjectWindow(p.schedule, now);
      if (!win) continue;
      byProj.set(p.id, {
        id: `proj-${p.id}`,
        projectId: p.id,
        title: p.title,
        color: p.color ?? '#FF7A00',
        startMinute: win.startMin,
        endMinute: win.endMin,
      });
    }
    for (const s of slots) {
      if (s.slotType !== 'project_container') continue;
      const pid = s.projectId ?? s.refId;
      if (!pid || byProj.has(pid)) continue;
      const proj = workspaceStore.projects.find((p) => p.id === pid);
      byProj.set(pid, {
        id: s.id,
        projectId: pid,
        title: proj?.title ?? s.title,
        color: proj?.color ?? '#FF7A00',
        startMinute: s.startMinute,
        endMinute: s.endMinute,
      });
    }
    return Array.from(byProj.values());
  });

  const projectContainerById = $derived(
    new Map(activeProjectContainers.map((c) => [c.projectId, c])),
  );

  const slotByKey = $derived(new Map(nonSleepSlots.map((s) => [slotKey(s), s])));

  function resolveParentKey(slot: ScheduleSlotDto): string | null {
    const pid = slot.parentObjectId ?? resolveObject(slot)?.parentObjectId ?? null;
    if (!pid || pid === slotKey(slot)) return null;
    return slotByKey.has(pid) ? pid : null;
  }

  const slotNestingMap = $derived.by(() => {
    const map = new Map<
      string,
      { depth: number; headerClearancePx: number; parentKey: string | null; inProject: boolean }
    >();
    for (const s of nonSleepSlots) {
      const k = slotKey(s);
      const times = effectiveTimes(s);
      const pKey = resolveParentKey(s);
      let chainDepth = 0;
      let curKey: string | null = pKey;
      const seen = new Set<string>([k]);
      while (curKey && !seen.has(curKey) && chainDepth < 3) {
        seen.add(curKey);
        chainDepth++;
        const parentSlot = slotByKey.get(curKey);
        curKey = parentSlot ? resolveParentKey(parentSlot) : null;
      }

      const projId = s.projectId ?? resolveObject(s)?.projectIds?.[0] ?? null;
      const proj = projId ? projectContainerById.get(projId) : undefined;
      const inProject = Boolean(
        proj && times.start < proj.endMinute && times.end > proj.startMinute,
      );

      let headerClearancePx = 0;
      if (pKey) {
        const parentSlot = slotByKey.get(pKey);
        if (parentSlot) {
          const pTimes = effectiveTimes(parentSlot);
          const pVisStart = Math.max(pTimes.start, originMin);
          const cVisStart = Math.max(times.start, originMin);
          const diffPx = (cVisStart - pVisStart) * PX_PER_MIN;
          if (diffPx >= 0 && diffPx < 22) {
            headerClearancePx = Math.max(0, 22 - diffPx);
          }
        }
      }

      map.set(k, {
        depth: chainDepth + (inProject ? 1 : 0),
        headerClearancePx,
        parentKey: pKey,
        inProject,
      });
    }
    return map;
  });

  const layout = $derived.by(() => {
    const topLevel: Array<{ key: string; start: number; end: number }> = [];
    const childrenByParent = new Map<string, Array<{ key: string; start: number; end: number }>>();
    for (const s of nonSleepSlots) {
      const k = slotKey(s);
      const times = effectiveTimes(s);
      const pKey = resolveParentKey(s);
      if (pKey) {
        const arr = childrenByParent.get(pKey) ?? [];
        arr.push({ key: k, ...times });
        childrenByParent.set(pKey, arr);
      } else {
        topLevel.push({ key: k, ...times });
      }
    }
    const base = computeTimelineLayout(topLevel);
    const placements = new Map<string, TimelineColumnPlacement>(base.placements);
    for (const group of childrenByParent.values()) {
      const sub = computeTimelineLayout(group);
      for (const [k, pl] of sub.placements.entries()) {
        placements.set(k, pl);
      }
    }
    return { placements, clusters: base.clusters };
  });

  type MinuteInterval = { start: number; end: number };

  function subtractIntervals(base: MinuteInterval, cutters: MinuteInterval[]): MinuteInterval[] {
    let pieces: MinuteInterval[] = [{ start: base.start, end: base.end }];
    for (const cut of cutters) {
      if (cut.end <= base.start || cut.start >= base.end) continue;
      const next: MinuteInterval[] = [];
      for (const p of pieces) {
        if (cut.end <= p.start || cut.start >= p.end) {
          next.push(p);
        } else {
          if (cut.start > p.start) next.push({ start: p.start, end: cut.start });
          if (cut.end < p.end) next.push({ start: cut.end, end: p.end });
        }
      }
      pieces = next;
      if (pieces.length === 0) break;
    }
    return pieces;
  }

  function computeProjectLabelPlacement(
    visStart: number,
    visEnd: number,
    heightPx: number,
  ): { topPx: number; occluded: boolean } {
    const LABEL_HEIGHT_PX = 22;
    const LABEL_PAD_PX = 4;
    const occludedPx: MinuteInterval[] = [];
    for (const s of nonSleepSlots) {
      const t = effectiveTimes(s);
      if (t.end <= visStart || t.start >= visEnd) continue;
      const cardVisStart = Math.max(t.start, originMin);
      const cardVisEnd = Math.min(t.end, endMin);
      if (cardVisEnd <= cardVisStart) continue;
      const rawTop = (cardVisStart - visStart) * PX_PER_MIN;
      const rawBottom = (cardVisEnd - visStart) * PX_PER_MIN;
      const cardBottom = Math.max(rawTop + 24, rawBottom);
      const clippedTop = Math.max(0, rawTop);
      const clippedBottom = Math.min(heightPx, cardBottom);
      if (clippedBottom > clippedTop) {
        occludedPx.push({ start: clippedTop, end: clippedBottom });
      }
    }
    const free = subtractIntervals({ start: 0, end: heightPx }, occludedPx);
    for (const piece of free) {
      const needed = piece.start === 0 ? LABEL_HEIGHT_PX : LABEL_HEIGHT_PX + LABEL_PAD_PX;
      if (piece.end - piece.start >= needed) {
        return {
          topPx: piece.start === 0 ? 4 : piece.start + LABEL_PAD_PX,
          occluded: false,
        };
      }
    }
    return { topPx: 4, occluded: true };
  }

  const realGaps = $derived.by(() => {
    const ordered = layout.clusters;
    const gaps: Array<{ id: string; start: number; end: number; durMin: number; color?: string }> = [];

    const busyIntervals: MinuteInterval[] = [];
    for (const c of ordered) {
      const s = Math.max(c.start, originMin);
      const e = Math.min(c.end, endMin);
      if (e > s) busyIntervals.push({ start: s, end: e });
    }
    if (!sleepHiddenToday) {
      const mrStart = wakeMin;
      const mrRawEnd = mrStart + morningRitualMin;
      const mrParts =
        mrRawEnd <= 1440
          ? [{ start: mrStart, end: mrRawEnd }]
          : [
              { start: mrStart, end: 1440 },
              { start: 0, end: mrRawEnd - 1440 },
            ];
      for (const part of mrParts) {
        const s = Math.max(part.start, originMin);
        const e = Math.min(part.end, endMin);
        if (e > s) busyIntervals.push({ start: s, end: e });
      }

      const erEnd = effectiveBedtimeEnd;
      const erRawStart = erEnd - eveningRitualMin;
      const erParts =
        erRawStart >= 0
          ? [{ start: erRawStart, end: erEnd }]
          : [
              { start: 1440 + erRawStart, end: 1440 },
              { start: 0, end: erEnd },
            ];
      for (const part of erParts) {
        const s = Math.max(part.start, originMin);
        const e = Math.min(part.end, endMin);
        if (e > s) busyIntervals.push({ start: s, end: e });
      }
    }

    const projRects = activeProjectContainers
      .map((proj) => ({
        proj,
        start: Math.max(proj.startMinute, originMin),
        end: Math.min(proj.endMinute, endMin),
      }))
      .filter((r) => r.end > r.start);

    const claimedByProject: MinuteInterval[] = [];
    for (const pr of projRects) {
      const cutters = [...busyIntervals, ...claimedByProject];
      const freePieces = subtractIntervals({ start: pr.start, end: pr.end }, cutters);
      for (const piece of freePieces) {
        const durMin = piece.end - piece.start;
        if (durMin >= 10) {
          gaps.push({
            id: `projgap-${pr.proj.projectId}-${piece.start}-${piece.end}`,
            start: piece.start,
            end: piece.end,
            durMin,
            color: pr.proj.color,
          });
          claimedByProject.push(piece);
        }
      }
    }

    const projIntervals: MinuteInterval[] = projRects.map((r) => ({ start: r.start, end: r.end }));
    for (let i = 0; i < ordered.length - 1; i++) {
      const prev = ordered[i];
      const next = ordered[i + 1];
      const gStart = Math.max(prev.end, originMin);
      const gEnd = Math.min(next.start, endMin);
      if (gEnd <= gStart) continue;
      const extPieces = subtractIntervals({ start: gStart, end: gEnd }, projIntervals);
      for (const piece of extPieces) {
        const gapMin = piece.end - piece.start;
        if (gapMin >= 10) {
          gaps.push({
            id: `${prev.id}__${next.id}__${piece.start}`,
            start: piece.start,
            end: piece.end,
            durMin: gapMin,
          });
        }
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
    const wrapped = ((Math.round(min) % 1440) + 1440) % 1440;
    const h = Math.floor(wrapped / 60);
    const m = wrapped % 60;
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

  function beginSleepDrag(
    e: PointerEvent,
    kind: 'wake' | 'sleep' | 'morning_ritual' | 'evening_ritual',
    forcedMode?: 'shifted' | 'overnight',
    overrideBaseMin?: number,
  ) {
    e.stopPropagation();
    activeSleepDrag = kind;
    sleepDragStartY = e.clientY;
    if (kind === 'wake') {
      sleepDragMode = forcedMode ?? (isShiftedDaytimeSleep ? 'shifted' : 'overnight');
      sleepDragBaseMin = overrideBaseMin ?? wakeMin;
      sleepDragBaseOtherMin = effectiveBedtimeEnd;
    } else if (kind === 'sleep') {
      sleepDragMode = forcedMode ?? (isShiftedDaytimeSleep ? 'shifted' : 'overnight');
      sleepDragBaseMin = overrideBaseMin ?? effectiveBedtimeEnd;
      sleepDragBaseOtherMin = wakeMin;
    } else if (kind === 'morning_ritual') {
      sleepDragBaseMin = morningRitualMin;
    } else {
      sleepDragBaseMin = eveningRitualMin;
    }
    sleepDragMoved = false;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function moveSleepDrag(e: PointerEvent) {
    if (!activeSleepDrag) return;
    if (Math.abs(e.clientY - sleepDragStartY) > 4) {
      sleepDragMoved = true;
    }
    const deltaMin = Math.round((e.clientY - sleepDragStartY) / PX_PER_MIN / 5) * 5;
    if (activeSleepDrag === 'morning_ritual') {
      morningRitualPreview = Math.min(MORNING_RITUAL_MAX, Math.max(MORNING_RITUAL_MIN, sleepDragBaseMin + deltaMin));
      return;
    }
    if (activeSleepDrag === 'evening_ritual') {
      // Dragging UP increases evening ritual duration, dragging DOWN shrinks it
      eveningRitualPreview = Math.min(EVENING_RITUAL_MAX, Math.max(EVENING_RITUAL_MIN, sleepDragBaseMin - deltaMin));
      return;
    }

    if (activeSleepDrag === 'wake') {
      const nextWake = Math.min(1440, Math.max(0, sleepDragBaseMin + deltaMin));
      const baseSleep = sleepDragBaseOtherMin;
      if (sleepDragMode === 'shifted') {
        // Shifted/daytime sleep [sleep, wake]: keep wake >= sleep + 30 by pushing sleep up
        let nextSleep = baseSleep;
        if (nextWake - nextSleep < MIN_SLEEP_MIN) {
          nextSleep = Math.max(0, nextWake - MIN_SLEEP_MIN);
        }
        wakePreviewMin = Math.max(nextSleep + MIN_SLEEP_MIN, nextWake);
        sleepPreviewMin = nextSleep;
      } else {
        // Overnight sleep [sleep..1440] + [0..wake]: keep total >= 30 by pushing sleep up
        let nextSleep = baseSleep;
        const dur = (1440 - nextSleep) + nextWake;
        if (dur < MIN_SLEEP_MIN) {
          nextSleep = Math.max(0, 1440 - (MIN_SLEEP_MIN - nextWake));
        }
        wakePreviewMin = nextWake;
        sleepPreviewMin = nextSleep;
      }
    } else if (activeSleepDrag === 'sleep') {
      const nextSleep = Math.min(1440, Math.max(0, sleepDragBaseMin + deltaMin));
      const baseWake = sleepDragBaseOtherMin;
      if (sleepDragMode === 'shifted') {
        // Shifted/daytime sleep [sleep, wake]: dragging sleep DOWN toward wake pushes wake DOWN
        let nextWake = baseWake;
        if (nextWake - nextSleep < MIN_SLEEP_MIN) {
          nextWake = Math.min(1440, nextSleep + MIN_SLEEP_MIN);
        }
        sleepPreviewMin = Math.min(nextWake - MIN_SLEEP_MIN, nextSleep);
        wakePreviewMin = nextWake;
      } else {
        // Overnight sleep [sleep..1440] + [0..wake]: dragging sleep DOWN near 24:00 pushes wake DOWN from 00:00
        let nextWake = baseWake;
        const dur = (1440 - nextSleep) + nextWake;
        if (dur < MIN_SLEEP_MIN) {
          nextWake = Math.min(1440, MIN_SLEEP_MIN - (1440 - nextSleep));
        }
        sleepPreviewMin = nextSleep;
        wakePreviewMin = nextWake;
      }
    }
  }

  async function finishSleepDrag(kind: 'wake' | 'sleep' | 'morning_ritual' | 'evening_ritual') {
    if (activeSleepDrag !== kind) return;
    const wasMoved = sleepDragMoved;
    activeSleepDrag = null;
    sleepDragMoved = false;

    if (kind === 'morning_ritual') {
      const val = morningRitualPreview;
      morningRitualPreview = null;
      if (wasMoved && val !== null) {
        appStore.settings = { ...appStore.settings, morningRitualMin: val };
        await appStore.saveSettings({ morningRitualMin: val });
      }
      return;
    }

    if (kind === 'evening_ritual') {
      const val = eveningRitualPreview;
      eveningRitualPreview = null;
      if (wasMoved && val !== null) {
        appStore.settings = { ...appStore.settings, eveningRitualMin: val };
        await appStore.saveSettings({ eveningRitualMin: val });
      }
      return;
    }

    if (!wasMoved) {
      if (kind === 'wake') {
        wakeExpanded = false;
        wakePreviewMin = null;
        sleepPreviewMin = null;
      } else {
        sleepExpanded = false;
        sleepPreviewMin = null;
        wakePreviewMin = null;
      }
      return;
    }

    const nextWake = wakePreviewMin ?? appStore.settings.sleepEndMin;
    const nextSleep = sleepPreviewMin ?? appStore.settings.sleepStartMin;
    wakePreviewMin = null;
    sleepPreviewMin = null;
    const patch = {
      sleepEndMin: nextWake >= 1440 ? 0 : nextWake,
      sleepStartMin: nextSleep >= 1440 ? 0 : nextSleep,
    };
    appStore.settings = { ...appStore.settings, ...patch };
    await appStore.saveSettings(patch);
  }

  async function hideSleepToday(e: MouseEvent) {
    e.stopPropagation();
    wakeExpanded = false;
    sleepExpanded = false;
    wakePreviewMin = null;
    sleepPreviewMin = null;
    appStore.settings = { ...appStore.settings, sleepHiddenToday: true };
    await appStore.saveSettings({ sleepHiddenToday: true });
  }

  async function restoreSleepToday(e: MouseEvent) {
    e.stopPropagation();
    const patch = {
      sleepStartMin: appStore.settings.defaultSleepStartMin ?? 23 * 60,
      sleepEndMin: appStore.settings.defaultSleepEndMin ?? 7 * 60,
      sleepHiddenToday: false,
    };
    appStore.settings = { ...appStore.settings, ...patch };
    await appStore.saveSettings(patch);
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

<!-- Restore sleep pill with Zzz icon in the exact same style as dividerPill -->
{#snippet restoreSleepPill()}
  <span
    class="mx-2 px-2.5 py-0.5 flex items-center gap-2 rounded-full bg-black text-[#8E8E93] hover:text-[var(--accent)] transition-colors"
  >
    <svg viewBox="0 0 24 20" class="w-4 h-3.5 shrink-0" fill="none" aria-hidden="true">
      <text x="1" y="11" fill="currentColor" font-size="10" font-weight="700" font-family="ui-monospace, monospace">Z</text>
      <text x="9" y="14" fill="currentColor" font-size="8" font-weight="700" font-family="ui-monospace, monospace">z</text>
      <text x="15" y="17" fill="currentColor" font-size="6.5" font-weight="700" font-family="ui-monospace, monospace">z</text>
    </svg>
    <span class="text-[11px] font-medium">{i18n.t('scheduler.restore_sleep')}</span>
  </span>
{/snippet}

<!-- Shared Sleep Curtain Content with Hide Sleep Today button -->
{#snippet sleepCurtainContent(zoneHeight: number)}
  {#if zoneHeight >= 36}
    <span class="text-[11px] font-mono-num text-[#8E8E93]">
      {i18n.t('scheduler.sleep_block')} · {fmtTime(sleepMin)}–{fmtTime(wakeMin)} · {fmtSleepDuration(totalSleepMin)}
    </span>
    <button
      type="button"
      onclick={hideSleepToday}
      class="text-[10.5px] font-medium text-[#8E8E93] hover:text-[var(--accent)] transition-colors px-2 py-0.5 rounded-full hover:bg-white/5"
    >
      {i18n.t('scheduler.hide_sleep_today')}
    </button>
  {:else if zoneHeight >= 22}
    <div class="flex items-center gap-2 px-2">
      <span class="text-[10.5px] font-mono-num text-[#8E8E93]">
        {i18n.t('scheduler.sleep_block')} · {fmtTime(sleepMin)}–{fmtTime(wakeMin)} · {fmtSleepDuration(totalSleepMin)}
      </span>
      <span class="text-[#52525B]">·</span>
      <button
        type="button"
        onclick={hideSleepToday}
        class="text-[10.5px] font-medium text-[#8E8E93] hover:text-[var(--accent)] transition-colors"
      >
        {i18n.t('scheduler.hide_sleep_today')}
      </button>
    </div>
  {/if}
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

  <!-- Top divider: either Restore Sleep (when hidden today) OR Wake-Up line (free 0..1440) -->
  {#if sleepHiddenToday}
    <button
      type="button"
      onclick={restoreSleepToday}
      aria-label={i18n.t('scheduler.restore_sleep')}
      class="absolute left-11 right-0 -translate-y-1/2 z-30 flex items-center cursor-pointer"
      style="top: 0px;"
    >
      <div class="flex-1 h-px bg-[#3A3A3C]"></div>
      {@render restoreSleepPill()}
      <div class="flex-1 h-px bg-[#3A3A3C]"></div>
    </button>
  {:else if wakeExpanded || isShiftedDaytimeSleep}
    <div
      role="slider"
      tabindex="0"
      aria-label={i18n.t('scheduler.wake_time')}
      aria-valuemin={0}
      aria-valuemax={1440}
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

    <!-- Paired Sleep line at 00:00 when expanded upward so user can drag out a shifted sleep range (e.g. 05:00-12:00) -->
    {#if wakeExpanded && !isShiftedDaytimeSleep}
      <div
        role="slider"
        tabindex="0"
        aria-label={i18n.t('scheduler.sleep_time')}
        aria-valuemin={0}
        aria-valuemax={1440}
        aria-valuenow={0}
        onclick={(e) => e.stopPropagation()}
        onpointerdown={(e) => beginSleepDrag(e, 'sleep', 'shifted', 0)}
        onpointermove={moveSleepDrag}
        onpointerup={() => void finishSleepDrag('sleep')}
        onpointercancel={() => void finishSleepDrag('sleep')}
        class="absolute left-11 right-0 -translate-y-1/2 z-30 flex items-center touch-none cursor-ns-resize"
        style="top: 0px;"
      >
        <div class="flex-1 h-px {activeSleepDrag === 'sleep' ? 'bg-[var(--accent)]' : 'bg-[#3A3A3C]'}"></div>
        {@render dividerPill(i18n.t('scheduler.sleep_time'), 0, activeSleepDrag === 'sleep')}
        <div class="flex-1 h-px {activeSleepDrag === 'sleep' ? 'bg-[var(--accent)]' : 'bg-[#3A3A3C]'}"></div>
      </div>
    {/if}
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

  <!-- Project Containers background tint behind task blocks -->
  <div class="absolute top-0 bottom-0 left-12 right-9 pointer-events-none">
    {#each activeProjectContainers as proj (proj.id)}
      {@const visStart = Math.max(proj.startMinute, originMin)}
      {@const visEnd = Math.min(proj.endMinute, endMin)}
      {#if visEnd > visStart}
        {@const topPx = (visStart - originMin) * PX_PER_MIN}
        {@const heightPx = Math.max(24, (visEnd - visStart) * PX_PER_MIN)}
        <div
          class="absolute left-0 right-0 rounded-[14px] pointer-events-none z-[5]"
          style="top: {topPx}px; height: {heightPx}px; background-color: color-mix(in srgb, {proj.color} 5%, transparent);"
        ></div>
      {/if}
    {/each}
  </div>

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
        {@const nest = slotNestingMap.get(key) ?? {
          depth: 0,
          headerClearancePx: 0,
          parentKey: null,
          inProject: false,
        }}
        {@const insetL = nest.depth * 12}
        {@const insetR = nest.depth * 6}
        {@const padL = (pos.col > 0 ? 2 : 0) + insetL}
        {@const padR = (pos.col + pos.colSpan < pos.totalCols ? 2 : 0) + insetR}
        {@const isNarrow = pos.totalCols > 1 && pos.colSpan < pos.totalCols}
        {@const clippedTop = times.start < originMin}
        {@const clippedBottom = times.end > endMin}
        {@const visDurMin = visEnd - visStart}
        {@const rawTopPx = (visStart - originMin) * PX_PER_MIN}
        {@const rawHeightPx = Math.max(24, visDurMin * PX_PER_MIN)}
        {@const clearPx = Math.min(nest.headerClearancePx, Math.max(0, rawHeightPx - 22))}
        {@const topPx = rawTopPx + clearPx}
        {@const heightPx = Math.max(22, rawHeightPx - clearPx)}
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
        {@const blockZ = nest.parentKey ? 'z-[13]' : isSelected ? 'z-[15]' : 'z-10'}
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
            : 'transition-none'} {blockZ} {isSelected
            ? 'cursor-grab active:cursor-grabbing ring-1'
            : 'cursor-pointer hover:brightness-115'}"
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

  <!-- Project Containers foreground translucent overlay + dashed border + smart non-occluded label -->
  <div class="absolute top-0 bottom-0 left-12 right-9 pointer-events-none">
    {#each activeProjectContainers as proj (proj.id)}
      {@const visStart = Math.max(proj.startMinute, originMin)}
      {@const visEnd = Math.min(proj.endMinute, endMin)}
      {#if visEnd > visStart}
        {@const topPx = (visStart - originMin) * PX_PER_MIN}
        {@const heightPx = Math.max(24, (visEnd - visStart) * PX_PER_MIN)}
        {@const labelPos = computeProjectLabelPlacement(visStart, visEnd, heightPx)}
        <div
          class="absolute left-0 right-0 rounded-[14px] pointer-events-none z-[16]"
          style="top: {topPx}px; height: {heightPx}px; background-color: color-mix(in srgb, {proj.color} 4%, transparent); border: 1px dashed color-mix(in srgb, {proj.color} 52%, transparent);"
        >
          <div
            class="absolute left-2.5 right-2.5 flex items-center justify-between gap-2 text-[10.5px] font-medium {animateLayout
              ? 'transition-[top] duration-200 ease-out'
              : 'transition-none'} {labelPos.occluded
              ? 'bg-[#121212]/75 rounded-[6px] px-1.5 py-0.5 backdrop-blur-[2px]'
              : ''}"
            style="top: {labelPos.topPx}px; color: color-mix(in srgb, {proj.color} 88%, #FFFFFF); opacity: 0.92;"
          >
            <span class="truncate">{proj.title}</span>
            <span class="font-mono-num shrink-0 opacity-80">
              {fmtTime(proj.startMinute)}–{fmtTime(proj.endMinute)}
            </span>
          </div>
        </div>
      {/if}
    {/each}
  </div>

  <!-- Real inter-block gaps rendered vertically (digits-only) in narrow right gutter -->
  {#each realGaps as gap (gap.id)}
    {@const gapColor = gap.color ? `color-mix(in srgb, ${gap.color} 80%, #8E8E93)` : undefined}
    <div
      class="absolute right-0 w-8 flex items-center justify-center pointer-events-none {animateLayout
        ? 'transition-[top,height] duration-200 ease-out'
        : 'transition-none'}"
      style="top: {(gap.start - originMin) * PX_PER_MIN}px; height: {gap.durMin * PX_PER_MIN}px;"
    >
      {#if gap.durMin >= 15}
        {@render verticalDuration(gap.durMin, gapColor ? '' : 'text-[#6E6E73]', gapColor)}
      {:else}
        <span
          class="font-mono-num text-[9px] leading-none {gapColor ? '' : 'text-[#6E6E73]'}"
          style={gapColor ? `color: ${gapColor};` : undefined}
        >
          {gap.durMin}
        </span>
      {/if}
    </div>
  {/each}

  <!-- Morning Ritual Zone (right below wake line, draggable 15-60m, wraps across 00:00 if needed) -->
  {#if !sleepHiddenToday}
    {@const mrStart = wakeMin}
    {@const mrRawEnd = mrStart + morningRitualMin}
    {@const mrDisplayEnd = mrRawEnd % 1440}
    {@const mrSegments = mrRawEnd <= 1440
      ? [{ key: 'mr-main', start: mrStart, end: mrRawEnd, radiusClass: 'rounded-t-none rounded-b-[10px]', hasHandle: true }]
      : [
          { key: 'mr-bot', start: mrStart, end: 1440, radiusClass: 'rounded-none', hasHandle: false },
          { key: 'mr-top', start: 0, end: mrRawEnd - 1440, radiusClass: 'rounded-t-none rounded-b-[10px]', hasHandle: true },
        ]}
    {#each mrSegments as seg (seg.key)}
      {@const visStart = Math.max(seg.start, originMin)}
      {@const visEnd = Math.min(seg.end, endMin)}
      {#if visEnd > visStart}
        {@const topPx = (visStart - originMin) * PX_PER_MIN}
        {@const heightPx = (visEnd - visStart) * PX_PER_MIN}
        {@const segDur = visEnd - visStart}
        <div
          class="absolute left-12 right-9 {seg.radiusClass} pointer-events-none z-[12] flex items-center justify-center"
          style="top: {topPx}px; height: {heightPx}px; background-color: rgba(28, 28, 32, 0.42);"
        >
          {#if heightPx >= 18}
            <span class="inline-flex items-center gap-1.5 text-[10.5px] font-mono-num text-[#8E8E93] truncate px-2">
              <svg viewBox="0 0 24 24" class="w-3.5 h-3.5 shrink-0" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <circle cx="12" cy="12" r="4" />
                <path d="M12 2v2" />
                <path d="M12 20v2" />
                <path d="m4.93 4.93 1.41 1.41" />
                <path d="m17.66 17.66 1.41 1.41" />
                <path d="M2 12h2" />
                <path d="M20 12h2" />
                <path d="m6.34 17.66-1.41 1.41" />
                <path d="m19.07 4.93-1.41 1.41" />
              </svg>
              <span class="truncate">{i18n.t('scheduler.morning_ritual')} · {fmtTime(mrStart)}–{fmtTime(mrDisplayEnd)} · {morningRitualMin}{i18n.t('scheduler.unit_m')}</span>
            </span>
          {/if}
        </div>
        <div
          class="absolute right-0 w-8 flex items-center justify-center pointer-events-none z-[12]"
          style="top: {topPx}px; height: {Math.max(16, heightPx)}px;"
        >
          {@render verticalDuration(segDur, 'text-[#8E8E93]')}
        </div>
        {#if seg.hasHandle}
          <!-- Invisible thin resize handle on bottom edge of Morning Ritual block -->
          <div
            role="slider"
            tabindex="0"
            aria-label={i18n.t('scheduler.morning_ritual')}
            aria-valuemin={MORNING_RITUAL_MIN}
            aria-valuemax={MORNING_RITUAL_MAX}
            aria-valuenow={morningRitualMin}
            onclick={(e) => e.stopPropagation()}
            onpointerdown={(e) => beginSleepDrag(e, 'morning_ritual')}
            onpointermove={moveSleepDrag}
            onpointerup={() => void finishSleepDrag('morning_ritual')}
            onpointercancel={() => void finishSleepDrag('morning_ritual')}
            class="absolute left-12 right-9 -translate-y-1/2 h-2.5 z-[28] touch-none cursor-ns-resize {activeSleepDrag === 'morning_ritual' ? 'border-b border-[var(--accent)]' : ''}"
            style="top: {(seg.end - originMin) * PX_PER_MIN}px;"
          ></div>
        {/if}
      {/if}
    {/each}
  {/if}

  <!-- Evening Ritual Zone (right above sleep line, draggable 30-90m, wraps across 00:00 if needed) -->
  {#if !sleepHiddenToday}
    {@const erEnd = effectiveBedtimeEnd}
    {@const erRawStart = erEnd - eveningRitualMin}
    {@const erDisplayStart = ((erRawStart % 1440) + 1440) % 1440}
    {@const erSegments = erRawStart >= 0
      ? [{ key: 'er-main', start: erRawStart, end: erEnd, radiusClass: 'rounded-t-[10px] rounded-b-none', hasHandle: true }]
      : [
          { key: 'er-bot', start: 1440 + erRawStart, end: 1440, radiusClass: 'rounded-t-[10px] rounded-b-none', hasHandle: true },
          { key: 'er-top', start: 0, end: erEnd, radiusClass: 'rounded-none', hasHandle: false },
        ]}
    {#each erSegments as seg (seg.key)}
      {@const visStart = Math.max(seg.start, originMin)}
      {@const visEnd = Math.min(seg.end, endMin)}
      {#if visEnd > visStart}
        {@const topPx = (visStart - originMin) * PX_PER_MIN}
        {@const heightPx = (visEnd - visStart) * PX_PER_MIN}
        {@const segDur = visEnd - visStart}
        <div
          class="absolute left-12 right-9 {seg.radiusClass} pointer-events-none z-[12] flex items-center justify-center"
          style="top: {topPx}px; height: {heightPx}px; background-color: rgba(28, 28, 32, 0.42);"
        >
          {#if heightPx >= 18}
            <span class="inline-flex items-center gap-1.5 text-[10.5px] font-mono-num text-[#8E8E93] truncate px-2">
              <svg viewBox="0 0 24 24" class="w-3.5 h-3.5 shrink-0" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z" />
                <path d="M19 3v3" />
                <path d="M20.5 4.5h-3" />
              </svg>
              <span class="truncate">{i18n.t('scheduler.evening_ritual')} · {fmtTime(erDisplayStart)}–{fmtTime(erEnd)} · {eveningRitualMin}{i18n.t('scheduler.unit_m')}</span>
            </span>
          {/if}
        </div>
        <div
          class="absolute right-0 w-8 flex items-center justify-center pointer-events-none z-[12]"
          style="top: {topPx}px; height: {Math.max(16, heightPx)}px;"
        >
          {@render verticalDuration(segDur, 'text-[#8E8E93]')}
        </div>
        {#if seg.hasHandle}
          <!-- Invisible thin resize handle on top edge of Evening Ritual block -->
          <div
            role="slider"
            tabindex="0"
            aria-label={i18n.t('scheduler.evening_ritual')}
            aria-valuemin={EVENING_RITUAL_MIN}
            aria-valuemax={EVENING_RITUAL_MAX}
            aria-valuenow={eveningRitualMin}
            onclick={(e) => e.stopPropagation()}
            onpointerdown={(e) => beginSleepDrag(e, 'evening_ritual')}
            onpointermove={moveSleepDrag}
            onpointerup={() => void finishSleepDrag('evening_ritual')}
            onpointercancel={() => void finishSleepDrag('evening_ritual')}
            class="absolute left-12 right-9 -translate-y-1/2 h-2.5 z-[28] touch-none cursor-ns-resize {activeSleepDrag === 'evening_ritual' ? 'border-t border-[var(--accent)]' : ''}"
            style="top: {(seg.start - originMin) * PX_PER_MIN}px;"
          ></div>
        {/if}
      {/if}
    {/each}
  {/if}

  <!-- Shifted / Daytime Sleep Curtain (e.g. 05:00-12:00) -->
  {#if !sleepHiddenToday && isShiftedDaytimeSleep}
    {@const shTop = (sleepMin - originMin) * PX_PER_MIN}
    {@const shHeight = Math.max(0, (wakeMin - sleepMin) * PX_PER_MIN)}
    <div
      class="absolute left-12 right-9 rounded-[10px] z-20 flex flex-col items-center justify-center gap-1.5"
      style="top: {shTop}px; height: {shHeight}px; background-color: rgba(12, 12, 14, 0.72);"
    >
      {@render sleepCurtainContent(shHeight)}
    </div>
    <div
      class="absolute right-0 w-8 flex items-center justify-center pointer-events-none z-20"
      style="top: {shTop}px; height: {Math.max(24, shHeight)}px;"
    >
      {@render verticalDuration(totalSleepMin, 'text-[#8E8E93]')}
    </div>
  {/if}

  <!-- Expanded Morning Sleep Curtain ABOVE task blocks (z-20 darkens overlapping blocks) -->
  {#if !sleepHiddenToday && !isShiftedDaytimeSleep && wakeExpanded}
    {@const wakeZoneHeight = Math.max(0, (wakeMin - originMin) * PX_PER_MIN)}
    <div
      class="absolute left-12 right-9 rounded-t-[10px] z-20 flex flex-col items-center justify-center gap-1.5"
      style="top: 0px; height: {wakeZoneHeight}px; background-color: rgba(12, 12, 14, 0.68);"
    >
      {@render sleepCurtainContent(wakeZoneHeight)}
    </div>
    <div
      class="absolute right-0 w-8 flex items-center justify-center pointer-events-none z-20"
      style="top: 0px; height: {Math.max(24, wakeZoneHeight)}px;"
    >
      {@render verticalDuration(wakeMin, 'text-[#8E8E93]')}
    </div>
  {/if}

  <!-- Expanded Evening Sleep Curtain ABOVE task blocks (z-20 darkens overlapping blocks) -->
  {#if !sleepHiddenToday && !isShiftedDaytimeSleep && sleepExpanded}
    {@const sleepTop = (effectiveBedtimeEnd - originMin) * PX_PER_MIN}
    {@const sleepZoneHeight = Math.max(0, (1440 - effectiveBedtimeEnd) * PX_PER_MIN)}
    <div
      class="absolute left-12 right-9 rounded-b-[10px] z-20 flex flex-col items-center justify-center gap-1.5"
      style="top: {sleepTop}px; height: {sleepZoneHeight}px; background-color: rgba(12, 12, 14, 0.68);"
    >
      {@render sleepCurtainContent(sleepZoneHeight)}
    </div>
    <div
      class="absolute right-0 w-8 flex items-center justify-center pointer-events-none z-20"
      style="top: {sleepTop}px; height: {Math.max(24, sleepZoneHeight)}px;"
    >
      {@render verticalDuration(1440 - effectiveBedtimeEnd, 'text-[#8E8E93]')}
    </div>
  {/if}

  <!-- Bottom divider: either Restore Sleep (when hidden today) OR Bedtime line (free 0..1440) -->
  {#if sleepHiddenToday}
    <button
      type="button"
      onclick={restoreSleepToday}
      aria-label={i18n.t('scheduler.restore_sleep')}
      class="absolute left-11 right-0 -translate-y-1/2 z-30 flex items-center cursor-pointer"
      style="top: {totalHeightPx}px;"
    >
      <div class="flex-1 h-px bg-[#3A3A3C]"></div>
      {@render restoreSleepPill()}
      <div class="flex-1 h-px bg-[#3A3A3C]"></div>
    </button>
  {:else if sleepExpanded || isShiftedDaytimeSleep}
    <div
      role="slider"
      tabindex="0"
      aria-label={i18n.t('scheduler.sleep_time')}
      aria-valuemin={0}
      aria-valuemax={1440}
      aria-valuenow={effectiveBedtimeEnd}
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
      style="top: {(effectiveBedtimeEnd - originMin) * PX_PER_MIN}px;"
    >
      <div class="flex-1 h-px {activeSleepDrag === 'sleep' ? 'bg-[var(--accent)]' : 'bg-[#3A3A3C]'}"></div>
      {@render dividerPill(i18n.t('scheduler.sleep_time'), sleepMin, activeSleepDrag === 'sleep')}
      <div class="flex-1 h-px {activeSleepDrag === 'sleep' ? 'bg-[var(--accent)]' : 'bg-[#3A3A3C]'}"></div>
    </div>

    <!-- Paired Wake line at 00:00 (bottom) when expanded downward -->
    {#if sleepExpanded && !isShiftedDaytimeSleep}
      <div
        role="slider"
        tabindex="0"
        aria-label={i18n.t('scheduler.wake_time')}
        aria-valuemin={0}
        aria-valuemax={1440}
        aria-valuenow={1440}
        onclick={(e) => e.stopPropagation()}
        onpointerdown={(e) => beginSleepDrag(e, 'wake', 'shifted', 1440)}
        onpointermove={moveSleepDrag}
        onpointerup={() => void finishSleepDrag('wake')}
        onpointercancel={() => void finishSleepDrag('wake')}
        class="absolute left-11 right-0 -translate-y-1/2 z-30 flex items-center touch-none cursor-ns-resize"
        style="top: {totalHeightPx}px;"
      >
        <div class="flex-1 h-px {activeSleepDrag === 'wake' ? 'bg-[var(--accent)]' : 'bg-[#3A3A3C]'}"></div>
        {@render dividerPill(i18n.t('scheduler.wake_time'), 0, activeSleepDrag === 'wake')}
        <div class="flex-1 h-px {activeSleepDrag === 'wake' ? 'bg-[var(--accent)]' : 'bg-[#3A3A3C]'}"></div>
      </div>
    {/if}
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
