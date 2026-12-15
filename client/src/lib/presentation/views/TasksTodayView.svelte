<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { slide } from 'svelte/transition';
  import { appStore } from '$lib/application/appStore.svelte';
  import { schedulerStore } from '$lib/application/schedulerStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { getDateZone } from '$lib/domain/dateColors';
  import { getEnergyMeta } from '$lib/domain/energyLevels';
  import { mapUnscheduledToI18nKey } from '$lib/i18n/errorMap';
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import ObjectCard from '$lib/presentation/cards/ObjectCard.svelte';
  import DailyEnergyModal from '$lib/presentation/modals/DailyEnergyModal.svelte';
  import ScheduleTimeline from './ScheduleTimeline.svelte';

  let showEnergyModal = $state(false);
  function getNowMin(): number {
    const d = new Date();
    return d.getHours() * 60 + d.getMinutes();
  }
  let nowMin = $state(getNowMin());
  const isAfternoon = $derived(Math.floor(nowMin / 60) >= 13);

  onMount(() => {
    const id = setInterval(() => {
      nowMin = getNowMin();
    }, 30_000);
    return () => clearInterval(id);
  });

  $effect(() => {
    const objs = workspaceStore.allObjects;
    const budget = appStore.settings.dailyEnergyBudget;
    untrack(() => schedulerStore.syncFromObjects(objs, budget));
  });

  let collapsed = $state({
    scheduler: false,
    overdue: false,
    today: false,
    soon: false,
  });

  const allTasks = $derived(
    workspaceStore.allObjects.filter(
      (o) => o.type === 'task' && o.task && o.task.status !== 'done' && o.task.status !== 'wont_do',
    ),
  );

  function getTaskBucketZone(t: (typeof allTasks)[number]): 'overdue' | 'today' | 'soon' | 'other' {
    const ext = t.task;
    if (!ext) return 'other';
    const now = new Date();
    const nowSec = Math.floor(now.getTime() / 1000);
    const startOfTodaySec = Math.floor(
      new Date(now.getFullYear(), now.getMonth(), now.getDate(), 0, 0, 0).getTime() / 1000,
    );
    const endOfTodaySec = Math.floor(
      new Date(now.getFullYear(), now.getMonth(), now.getDate(), 23, 59, 59).getTime() / 1000,
    );

    const startTs = !ext.isAllDay ? ext.scheduledStartTs : null;
    if (startTs !== null && startTs !== undefined) {
      if (startTs < startOfTodaySec) return 'overdue';
      if (startTs <= endOfTodaySec) return 'today';
      const startZone = getDateZone(startTs, nowSec);
      return startZone === 'soon' ? 'soon' : 'other';
    }

    if (!ext.deadlineTs) return 'today';
    const dlZone = getDateZone(ext.deadlineTs, nowSec);
    if (dlZone === 'overdue' || dlZone === 'today' || dlZone === 'soon') {
      return dlZone;
    }
    return 'other';
  }

  const overdueTasks = $derived(allTasks.filter((t) => getTaskBucketZone(t) === 'overdue'));

  const todayTasks = $derived(allTasks.filter((t) => getTaskBucketZone(t) === 'today'));

  const soonTasks = $derived(allTasks.filter((t) => getTaskBucketZone(t) === 'soon'));

  function fmtMin(min: number): string {
    const h = Math.floor(min / 60);
    const m = min % 60;
    return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`;
  }

  type GraphPoint = {
    xPct: number;
    yPct: number;
    svgX: number;
    svgY: number;
    energy: number;
    minute: number;
    shiftPx: number;
    dotOffsetPx: number;
    showTimeLabel: boolean;
    showEnergyLabel: boolean;
    kind: 'start' | 'end';
    opacity: number;
    color: string;
  };
  type GraphRenderData = {
    zeroYPct: number;
    nowXPct: number | null;
    pointsAttr: string;
    coords: GraphPoint[];
  };

  const graphData = $derived.by((): GraphRenderData | null => {
    const res = schedulerStore.scheduleResult;
    if (!res) return null;

    const activeSlots = res.slots
      .filter((s) => s.slotType !== 'sleep' && s.slotType !== 'project_container')
      .sort((a, b) => a.startMinute - b.startMinute || a.endMinute - b.endMinute);
    if (activeSlots.length === 0) return null;

    const firstMin = Math.min(...activeSlots.map((s) => s.startMinute));
    const lastMin = Math.max(...activeSlots.map((s) => s.endMinute));
    const spanMin = Math.max(30, lastMin - firstMin);

    const startBudget = appStore.settings.dailyEnergyBudget;
    const energyAt = (minute: number): number => {
      let total = startBudget;
      for (const s of activeSlots) {
        if (s.energyDelta === 0) continue;
        if (minute >= s.endMinute) {
          total += s.energyDelta;
        } else if (minute > s.startMinute) {
          const dur = Math.max(1, s.endMinute - s.startMinute);
          total += s.energyDelta * ((minute - s.startMinute) / dur);
        }
      }
      return total;
    };

    const rawEvents: Array<{
      minute: number;
      kind: 'start' | 'end';
      color: string;
      rawEnergy: number;
      energy: number;
    }> = [];

    for (const s of activeSlots) {
      const col = getEnergyMeta(s.energyKind).color;
      rawEvents.push({ minute: s.startMinute, kind: 'start', color: col, rawEnergy: 0, energy: 0 });
      rawEvents.push({ minute: s.endMinute, kind: 'end', color: col, rawEnergy: 0, energy: 0 });
    }

    rawEvents.sort(
      (a, b) => a.minute - b.minute || (a.kind === 'end' ? 0 : 1) - (b.kind === 'end' ? 0 : 1),
    );

    for (const ev of rawEvents) {
      ev.rawEnergy = energyAt(ev.minute);
      ev.energy = Math.round(ev.rawEnergy);
    }

    const maxE = Math.max(startBudget, ...rawEvents.map((e) => e.rawEnergy));
    const minE = Math.min(0, ...rawEvents.map((e) => e.rawEnergy));
    const spanE = Math.max(1, maxE - minE);

    const coords: GraphPoint[] = [];
    let lastVisibleTimeXPct = -Infinity;

    for (let idx = 0; idx < rawEvents.length; idx++) {
      const ev = rawEvents[idx];
      const prev = idx > 0 ? rawEvents[idx - 1] : null;
      const next = idx < rawEvents.length - 1 ? rawEvents[idx + 1] : null;
      const sameAsPrev = prev !== null && prev.minute === ev.minute;
      const sameAsNext = next !== null && next.minute === ev.minute;

      const xPct = Math.min(100, Math.max(0, ((ev.minute - firstMin) / spanMin) * 100));
      const yPct = 52 - ((ev.rawEnergy - minE) / spanE) * 40;

      let dotOffsetPx = 0;
      if (sameAsNext && ev.kind === 'end') dotOffsetPx = -4;
      else if (sameAsPrev && ev.kind === 'start') dotOffsetPx = 4;

      const showTimeLabel = !sameAsPrev;
      let shiftPx = 0;
      if (showTimeLabel) {
        if (idx > 0 && Math.abs(xPct - lastVisibleTimeXPct) < 3.2) {
          shiftPx = 11;
        }
        lastVisibleTimeXPct = xPct;
      }

      const prevCoord = coords[coords.length - 1];
      const showEnergyLabel =
        !sameAsPrev &&
        !(prevCoord && Math.abs(xPct - prevCoord.xPct) < 2.2 && ev.energy === prevCoord.energy);

      coords.push({
        xPct,
        yPct,
        svgX: xPct * 10,
        svgY: yPct,
        energy: ev.energy,
        minute: ev.minute,
        shiftPx,
        dotOffsetPx,
        showTimeLabel,
        showEnergyLabel,
        kind: ev.kind,
        opacity: 1,
        color: ev.color,
      });
    }

    const zeroYPct = 52 - ((0 - minE) / spanE) * 40;
    const pointsAttr = coords.map((c) => `${c.svgX.toFixed(1)},${c.svgY.toFixed(1)}`).join(' ');

    const nowXPct =
      nowMin >= firstMin && nowMin <= lastMin
        ? Math.min(100, Math.max(0, ((nowMin - firstMin) / spanMin) * 100))
        : null;

    return {
      zeroYPct,
      nowXPct,
      pointsAttr,
      coords,
    };
  });

  function sampleCoords(coords: GraphPoint[], targetLen: number): GraphPoint[] {
    if (coords.length === targetLen) return coords;
    const out: GraphPoint[] = [];
    for (let i = 0; i < targetLen; i++) {
      const srcIdx = Math.min(
        coords.length - 1,
        Math.round((i * (coords.length - 1)) / Math.max(1, targetLen - 1)),
      );
      out.push(coords[srcIdx]);
    }
    return out;
  }

  let animGraph = $state<GraphRenderData | null>(null);
  let currentRendered: GraphRenderData | null = null;
  let rafId: number | null = null;

  $effect(() => {
    const target = graphData;
    if (rafId !== null) {
      cancelAnimationFrame(rafId);
      rafId = null;
    }
    if (!target) {
      animGraph = null;
      currentRendered = null;
      return;
    }
    if (!currentRendered || currentRendered.coords.length === 0) {
      animGraph = target;
      currentRendered = target;
      return;
    }

    const from = currentRendered;
    const to = target;
    const count = Math.max(from.coords.length, to.coords.length);
    const fromPts = sampleCoords(from.coords, count);
    const toPts = sampleCoords(to.coords, count);
    const startTime = performance.now();
    const DURATION_MS = 320;

    const tick = (now: number) => {
      const t = Math.min(1, (now - startTime) / DURATION_MS);
      if (t >= 1) {
        animGraph = to;
        currentRendered = to;
        rafId = null;
        return;
      }
      const ease = 1 - Math.pow(1 - t, 3);
      const zeroYPct = from.zeroYPct + (to.zeroYPct - from.zeroYPct) * ease;
      const coords: GraphPoint[] = [];
      for (let i = 0; i < count; i++) {
        const a = fromPts[i];
        const b = toPts[i];
        const xPct = a.xPct + (b.xPct - a.xPct) * ease;
        const yPct = a.yPct + (b.yPct - a.yPct) * ease;
        const shiftPx = a.shiftPx + (b.shiftPx - a.shiftPx) * ease;
        const dotOffsetPx = a.dotOffsetPx + (b.dotOffsetPx - a.dotOffsetPx) * ease;
        const energy = Math.round(a.energy + (b.energy - a.energy) * ease);
        const minute = b.minute;
        const opacity = i >= to.coords.length ? 1 - ease : i >= from.coords.length ? ease : 1;
        coords.push({
          xPct,
          yPct,
          svgX: xPct * 10,
          svgY: yPct,
          energy,
          minute,
          shiftPx,
          dotOffsetPx,
          showTimeLabel: b.showTimeLabel,
          showEnergyLabel: b.showEnergyLabel,
          kind: b.kind,
          opacity,
          color: b.color,
        });
      }
      const nowXPct =
        from.nowXPct !== null && to.nowXPct !== null
          ? from.nowXPct + (to.nowXPct - from.nowXPct) * ease
          : to.nowXPct;
      const frame: GraphRenderData = {
        zeroYPct,
        nowXPct,
        pointsAttr: coords.map((c) => `${c.svgX.toFixed(1)},${c.svgY.toFixed(1)}`).join(' '),
        coords,
      };
      animGraph = frame;
      currentRendered = frame;
      rafId = requestAnimationFrame(tick);
    };

    rafId = requestAnimationFrame(tick);
    return () => {
      if (rafId !== null) {
        cancelAnimationFrame(rafId);
        rafId = null;
      }
    };
  });

  const displayGraph = $derived(animGraph ?? graphData);

  function openScheduledObject(objectId: string | null) {
    if (!objectId) return;
    workspaceStore.openObjectEditor(objectId);
  }
</script>

<div class="max-w-4xl mx-auto py-2 flex flex-col gap-5">
  <!-- Energy-Saving CSP Auto-Scheduler Tab (pure #000000, collapsible like Overdue/Today) -->
  <section class="flex flex-col gap-3">
    <div class="flex flex-wrap items-center justify-between gap-2 px-1 py-0.5">
      <button
        type="button"
        onclick={() => (collapsed.scheduler = !collapsed.scheduler)}
        class="inline-flex items-center gap-1.5 text-left hover:opacity-85 transition-opacity"
      >
        <UI_ICONS.ChevronDown
          size={14}
          class="text-[var(--accent)] transition-transform duration-150 {collapsed.scheduler ? '-rotate-90' : ''}"
        />
        <UI_ICONS.Zap size={14} class="text-[var(--accent)] shrink-0" />
        <span class="text-xs font-semibold uppercase tracking-wider text-[var(--accent)]">
          {i18n.t('scheduler.title')}
        </span>
      </button>

      <div class="flex items-center gap-3 ml-auto">
        <!-- Daily Energy button (NO black pill bg/border; clickable to open ruler modal) -->
        <button
          type="button"
          onclick={() => (showEnergyModal = true)}
          class="inline-flex items-center gap-1.5 text-xs font-mono-num text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition-colors py-1"
        >
          <span>{i18n.t('scheduler.energy_budget')}:</span>
          <strong class="text-[var(--accent)]">
            {schedulerStore.scheduleResult
              ? `${schedulerStore.scheduleResult.remainingEnergy}/${appStore.settings.dailyEnergyBudget}`
              : appStore.settings.dailyEnergyBudget}
          </strong>
        </button>

        <!-- Plan Day / Rest of Day button (NO orange fill bg; clean accent text & icon) -->
        <button
          type="button"
          onclick={() => schedulerStore.generateDay()}
          class="inline-flex items-center gap-1.5 rounded-xl px-2 py-1 text-xs font-semibold text-[var(--accent)] hover:bg-[var(--accent-tint)] transition-colors"
        >
          <UI_ICONS.Zap size={13} />
          <span>{isAfternoon ? i18n.t('scheduler.plan_rest_of_day') : i18n.t('scheduler.plan_day')}</span>
        </button>
      </div>
    </div>

    {#if !collapsed.scheduler}
      <div transition:slide={{ duration: 180 }} class="flex flex-col gap-3">

    <!-- Full-Width Transparent Energy Curve Graph with vertical timestamps directly below every point -->
    {#if displayGraph}
      <div class="w-full pt-2 pb-1">
        <div class="relative w-full h-36">
          <svg
            viewBox="0 0 1000 100"
            preserveAspectRatio="none"
            class="w-full h-full overflow-visible"
          >
            <defs>
              <linearGradient
                id="energy-curve-grad"
                gradientUnits="userSpaceOnUse"
                x1="0"
                y1="0"
                x2="1000"
                y2="0"
              >
                {#each displayGraph.coords as pt, idx (idx)}
                  <stop offset="{pt.xPct.toFixed(2)}%" stop-color={pt.color} />
                {/each}
              </linearGradient>
            </defs>
            <line
              x1="0"
              y1={displayGraph.zeroYPct}
              x2="1000"
              y2={displayGraph.zeroYPct}
              stroke="#2E2E32"
              stroke-dasharray="4 4"
              vector-effect="non-scaling-stroke"
            />
            <polyline
              fill="none"
              stroke="url(#energy-curve-grad)"
              stroke-width="2"
              stroke-linejoin="round"
              vector-effect="non-scaling-stroke"
              points={displayGraph.pointsAttr}
            />
          </svg>

          <!-- Vertical current-time indicator line on the graph -->
          {#if displayGraph.nowXPct !== null}
            <div
              class="absolute top-1 bottom-[38%] -translate-x-1/2 flex flex-col items-center pointer-events-none"
              style="left: {displayGraph.nowXPct}%;"
            >
              <span class="h-1.5 w-1.5 rounded-full bg-[#EF4444]"></span>
              <div class="flex-1 w-[1.5px] bg-[#EF4444]/80"></div>
            </div>
          {/if}

          <!-- Every point: hollow Start dot / solid End dot + energy value above + vertical timestamp directly underneath -->
          {#each displayGraph.coords as pt, idx (idx)}
            {#if pt.kind === 'start'}
              <span
                class="absolute h-2.5 w-2.5 rounded-full -translate-x-1/2 -translate-y-1/2 pointer-events-none transition-colors duration-200"
                style="left: calc({pt.xPct}% + {pt.dotOffsetPx}px); top: {pt.yPct}%; opacity: {pt.opacity}; background-color: #000000; border: 2px solid {pt.color};"
              ></span>
            {:else}
              <span
                class="absolute h-2 w-2 rounded-full -translate-x-1/2 -translate-y-1/2 pointer-events-none transition-colors duration-200"
                style="left: calc({pt.xPct}% + {pt.dotOffsetPx}px); top: {pt.yPct}%; opacity: {pt.opacity}; background-color: {pt.color};"
              ></span>
            {/if}
            {#if pt.showEnergyLabel}
              <span
                class="absolute text-[10px] font-mono-num text-[#E5E5EA] leading-none pointer-events-none {idx === 0
                  ? 'translate-x-0'
                  : idx === displayGraph.coords.length - 1
                    ? '-translate-x-full'
                    : '-translate-x-1/2'}"
                style="left: {pt.xPct}%; top: {Math.max(0, pt.yPct - 12)}%; opacity: {pt.opacity};"
              >
                {pt.energy > 0 ? `+${pt.energy}` : pt.energy}
              </span>
            {/if}
            {#if pt.showTimeLabel}
              <span
                class="absolute text-[9.5px] font-mono-num text-[#8E8E93] leading-none pointer-events-none select-none"
                style="left: calc({pt.xPct}% + {pt.shiftPx}px); top: 62%; opacity: {pt.opacity}; writing-mode: vertical-rl; transform: translateX({idx === 0 ? '0%' : idx === displayGraph.coords.length - 1 ? '-100%' : '-50%'}) rotate(180deg);"
              >
                {fmtMin(pt.minute)}
              </span>
            {/if}
          {/each}
        </div>
      </div>
    {/if}

    <!-- Interactive Effort-Colored Vertical Timeline (no background!) -->
    {#if schedulerStore.slots.length > 0}
      <ScheduleTimeline slots={schedulerStore.slots} onOpenObject={openScheduledObject} />
    {/if}

    <!-- Unscheduled items (clickable -> opens object!) -->
    {#if (schedulerStore.scheduleResult?.unscheduled.length ?? 0) > 0}
      <div class="rounded-[10px] bg-[var(--status-error-tint)] border border-[var(--status-error)]/40 p-2.5 flex flex-col gap-1">
        <span class="text-[11px] font-semibold uppercase text-[var(--status-error-text)]">
          {i18n.t('scheduler.unscheduled')}
        </span>
        {#each schedulerStore.scheduleResult?.unscheduled ?? [] as item (item.objectId)}
          <button
            type="button"
            onclick={() => openScheduledObject(item.objectId)}
            class="w-full text-left flex items-center justify-between gap-2 text-xs rounded-[6px] px-1 py-0.5 hover:bg-black/25 transition-colors cursor-pointer"
          >
            <span class="truncate text-[var(--text-primary)]">{item.title || i18n.t('task_editor.untitled')}</span>
            <span class="text-[var(--status-error-text)] shrink-0">{i18n.t(mapUnscheduledToI18nKey(item.code))}</span>
          </button>
        {/each}
      </div>
    {/if}
      </div>
    {/if}
  </section>

  <!-- 1. Collapsible Overdue Section -->
  {#if overdueTasks.length > 0}
    <section class="flex flex-col gap-2">
      <button
        type="button"
        onclick={() => (collapsed.overdue = !collapsed.overdue)}
        class="w-full flex items-center justify-between px-1 py-0.5 text-left hover:opacity-85 transition-opacity"
      >
        <span class="inline-flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wider text-[var(--status-error-text)]">
          <UI_ICONS.ChevronDown
            size={14}
            class="transition-transform duration-150 {collapsed.overdue ? '-rotate-90' : ''}"
          />
          <span>{i18n.t('scheduler.overdue')}</span>
        </span>
        <span class="font-mono-num text-xs text-[var(--status-error-text)]">{overdueTasks.length}</span>
      </button>
      {#if !collapsed.overdue}
        <div class="flex flex-col gap-[6px]">
          {#each overdueTasks as task (task.id)}
            <ObjectCard object={task} viewMode={appStore.settings.defaultCardViewMode} />
          {/each}
        </div>
      {/if}
    </section>
  {/if}

  <!-- 2. Collapsible Today Section -->
  <section class="flex flex-col gap-2">
    <button
      type="button"
      onclick={() => (collapsed.today = !collapsed.today)}
      class="w-full flex items-center justify-between px-1 py-0.5 text-left hover:opacity-85 transition-opacity"
    >
      <span class="inline-flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wider text-[#6BD968]">
        <UI_ICONS.ChevronDown
          size={14}
          class="transition-transform duration-150 {collapsed.today ? '-rotate-90' : ''}"
        />
        <span>{i18n.t('scheduler.today_section')}</span>
      </span>
      <span class="font-mono-num text-xs text-[#6BD968]">{todayTasks.length}</span>
    </button>
    {#if !collapsed.today}
      {#if todayTasks.length === 0}
        <div class="rounded-[14px] bg-[var(--surface-card)] border border-[var(--border-default)] p-6 text-center text-sm text-[var(--text-secondary)]">
          {i18n.t('common.empty')}
        </div>
      {:else}
        <div class="flex flex-col gap-[6px]">
          {#each todayTasks as task (task.id)}
            <ObjectCard object={task} viewMode={appStore.settings.defaultCardViewMode} />
          {/each}
        </div>
      {/if}
    {/if}
  </section>

  <!-- 3. Collapsible Next 7 Days Section -->
  {#if soonTasks.length > 0}
    <section class="flex flex-col gap-2">
      <button
        type="button"
        onclick={() => (collapsed.soon = !collapsed.soon)}
        class="w-full flex items-center justify-between px-1 py-0.5 text-left hover:opacity-85 transition-opacity"
      >
        <span class="inline-flex items-center gap-1.5 text-xs font-semibold uppercase tracking-wider text-[#FF7A00]">
          <UI_ICONS.ChevronDown
            size={14}
            class="transition-transform duration-150 {collapsed.soon ? '-rotate-90' : ''}"
          />
          <span>{i18n.t('scheduler.next_week')}</span>
        </span>
        <span class="font-mono-num text-xs text-[#FF7A00]">{soonTasks.length}</span>
      </button>
      {#if !collapsed.soon}
        <div class="flex flex-col gap-[6px]">
          {#each soonTasks as task (task.id)}
            <ObjectCard object={task} viewMode={appStore.settings.defaultCardViewMode} />
          {/each}
        </div>
      {/if}
    </section>
  {/if}
</div>

{#if showEnergyModal}
  <DailyEnergyModal onClose={() => (showEnergyModal = false)} />
{/if}
