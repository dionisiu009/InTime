<script lang="ts">
  import { schedulerStore } from '$lib/application/schedulerStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { getDateZone } from '$lib/domain/dateColors';
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';

  const mode = $derived(schedulerStore.timerMode);
  let taskMenuOpen = $state(false);
  let showAdvanced = $state(false);

  // Moved Pomodoro rulers state (from DurationEnergyModal)
  const POMO_COUNTS = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
  const POMO_LEN_STEPS = [5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60];
  const SHORT_BREAK_STEPS = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
  const LONG_BREAK_STEPS = [5, 10, 15, 20, 25, 30, 35, 40, 45];

  let pomoIdx = $state(1); // 2 pomo
  let pomoLenIdx = $state(4); // 25 min
  let shortMinIdx = $state(4); // 5 min
  let shortEvery = $state(1);
  let longMinIdx = $state(2); // 15 min
  let longEvery = $state(4);

  const pomoCount = $derived(POMO_COUNTS[pomoIdx] ?? 1);
  const pomoLenMin = $derived(POMO_LEN_STEPS[pomoLenIdx] ?? 25);
  const shortBreakMin = $derived(SHORT_BREAK_STEPS[shortMinIdx] ?? 5);
  const longBreakMin = $derived(LONG_BREAK_STEPS[longMinIdx] ?? 15);

  const breakBreakdown = $derived.by(() => {
    let shortCount = 0;
    let longCount = 0;
    for (let i = 1; i < pomoCount; i++) {
      if (longEvery > 0 && i % longEvery === 0) longCount++;
      else if (shortEvery > 0 && i % shortEvery === 0) shortCount++;
    }
    return { shortCount, longCount };
  });

  const totalPomoMin = $derived(
    pomoCount * pomoLenMin +
      breakBreakdown.shortCount * shortBreakMin +
      breakBreakdown.longCount * longBreakMin,
  );

  // Ordered task list for Focus selector:
  // 1. Overdue tasks first
  // 2. Today tasks in scheduled order (scheduledStartTs ascending)
  // 3. Today tasks without exact scheduled time sorted by largest duration descending
  const focusTasks = $derived.by(() => {
    const now = new Date();
    const nowSec = Math.floor(now.getTime() / 1000);
    const startOfTodaySec = Math.floor(
      new Date(now.getFullYear(), now.getMonth(), now.getDate(), 0, 0, 0).getTime() / 1000,
    );
    const endOfTodaySec = Math.floor(
      new Date(now.getFullYear(), now.getMonth(), now.getDate(), 23, 59, 59).getTime() / 1000,
    );

    const active = workspaceStore.allObjects.filter(
      (o) => o.type === 'task' && o.task && o.task.status !== 'done' && o.task.status !== 'wont_do',
    );

    const overdue: typeof active = [];
    const scheduledToday: typeof active = [];
    const untimedToday: typeof active = [];

    for (const t of active) {
      const ext = t.task!;
      const startTs = !ext.isAllDay ? ext.scheduledStartTs : null;
      if (startTs !== null && startTs !== undefined) {
        if (startTs < startOfTodaySec) {
          overdue.push(t);
        } else if (startTs <= endOfTodaySec) {
          scheduledToday.push(t);
        }
        continue;
      }
      if (!ext.deadlineTs) {
        untimedToday.push(t);
        continue;
      }
      const zone = getDateZone(ext.deadlineTs, nowSec);
      if (zone === 'overdue') overdue.push(t);
      else if (zone === 'today') untimedToday.push(t);
    }

    scheduledToday.sort((a, b) => (a.task?.scheduledStartTs ?? 0) - (b.task?.scheduledStartTs ?? 0));
    untimedToday.sort((a, b) => (b.task?.durationMin ?? 0) - (a.task?.durationMin ?? 0));

    return [
      ...overdue.map((task) => ({ task, isOverdue: true })),
      ...scheduledToday.map((task) => ({ task, isOverdue: false })),
      ...untimedToday.map((task) => ({ task, isOverdue: false })),
    ];
  });

  const activeTask = $derived(
    workspaceStore.allObjects.find((o) => o.id === schedulerStore.activeTaskId) ?? null,
  );

  // Tick-mark circular dial
  const TICK_COUNT = 80;
  const ticks = Array.from({ length: TICK_COUNT }, (_, i) => i);

  const progressFraction = $derived.by(() => {
    if (mode === 'stopwatch') {
      const sec = schedulerStore.elapsedSeconds;
      if (sec <= 0) return 0;
      const mod = sec % 60;
      return mod === 0 ? 1 : mod / 60;
    }
    return schedulerStore.plannedMinutes > 0
      ? Math.min(
          1,
          Math.max(0, 1 - schedulerStore.remainingSeconds / (schedulerStore.plannedMinutes * 60)),
        )
      : 0;
  });
  const litTicks = $derived(Math.round(progressFraction * TICK_COUNT));

  const displaySeconds = $derived(
    mode === 'stopwatch' ? schedulerStore.elapsedSeconds : schedulerStore.remainingSeconds,
  );

  const timeDisplay = $derived.by(() => {
    const totalSec = Math.max(0, displaySeconds);
    const hrs = Math.floor(totalSec / 3600);
    const mins = Math.floor((totalSec % 3600) / 60);
    const secs = totalSec % 60;
    if (hrs > 0) {
      return `${String(hrs).padStart(2, '0')}:${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
    }
    return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
  });

  const hasSessionProgress = $derived(
    mode === 'stopwatch'
      ? schedulerStore.elapsedSeconds > 0
      : schedulerStore.remainingSeconds < schedulerStore.plannedMinutes * 60,
  );

  function formatMinutes(total: number): string {
    if (total < 60) return `${total}${i18n.t('duration_modal.min_short')}`;
    const h = Math.floor(total / 60);
    const m = total % 60;
    if (m === 0) return `${h}${i18n.t('duration_modal.hour_short')}`;
    return `${h}${i18n.t('duration_modal.hour_short')} ${m}${i18n.t('duration_modal.min_short')}`;
  }

  function fmtTimeShort(ts: number | null | undefined): string {
    if (!ts) return '';
    const d = new Date(ts * 1000);
    return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
  }

  function selectFocusTask(id: string | null, durationMin: number) {
    taskMenuOpen = false;
    schedulerStore.selectTask(id, mode === 'pomodoro' ? pomoLenMin : durationMin);
  }

  function switchMode(next: 'pomodoro' | 'stopwatch') {
    if (mode === next) return;
    if (next === 'pomodoro') {
      schedulerStore.selectTask(schedulerStore.activeTaskId, pomoLenMin);
    }
    schedulerStore.setTimerMode(next);
  }

  // Drag/wheel handlers for Pomodoro rulers
  let activeDragKey: string | null = null;
  let dragStartX = 0;
  let dragAccumIdx = 0;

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
        const delta = Math.round((dragStartX - e.clientX) / stepPx);
        const next = Math.min(maxIdx, Math.max(0, dragAccumIdx + delta));
        if (next !== getIdx()) setIdx(next);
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
        if (next !== getIdx()) setIdx(next);
      },
    };
  }

  const pomoCountHandlers = makeDragHandlers('pomo', () => pomoIdx, (n) => (pomoIdx = n), POMO_COUNTS.length - 1, 24);
  const pomoLenHandlers = makeDragHandlers(
    'pomo_len',
    () => pomoLenIdx,
    (n) => {
      pomoLenIdx = n;
      if (mode === 'pomodoro' && !schedulerStore.isRunning) {
        schedulerStore.selectTask(schedulerStore.activeTaskId, POMO_LEN_STEPS[n] ?? 25);
      }
    },
    POMO_LEN_STEPS.length - 1,
    20,
  );
  const shortBreakHandlers = makeDragHandlers('short_b', () => shortMinIdx, (n) => (shortMinIdx = n), SHORT_BREAK_STEPS.length - 1, 18);
  const longBreakHandlers = makeDragHandlers('long_b', () => longMinIdx, (n) => (longMinIdx = n), LONG_BREAK_STEPS.length - 1, 22);
</script>

{#snippet pomoSubRuler(
  label: string,
  centerText: string,
  rightText: string,
  rightClickable: boolean,
  onRightClick: () => void,
  steps: number[],
  currentIdx: number,
  stepPx: number,
  accentColor: string,
  majorMod: number,
  handlers: ReturnType<typeof makeDragHandlers>,
  onPickIdx: (idx: number) => void,
)}
  <div class="flex flex-col gap-1">
    <div class="grid grid-cols-3 items-center text-[11.5px]">
      <span class="text-[#8E8E93] text-left truncate">{label}</span>
      <span class="font-mono-num font-semibold text-center" style="color: {accentColor};">{centerText}</span>
      {#if rightClickable}
        <button type="button" onclick={onRightClick} class="text-[#8E8E93] hover:text-white text-right truncate">
          {rightText}
        </button>
      {:else}
        <span class="text-[#8E8E93] text-right truncate">{rightText}</span>
      {/if}
    </div>
    <div
      role="slider"
      tabindex="0"
      aria-label={label}
      aria-valuemin={steps[0]}
      aria-valuemax={steps[steps.length - 1]}
      aria-valuenow={steps[currentIdx]}
      class="relative h-9 w-full overflow-hidden select-none touch-none cursor-ew-resize"
      onpointerdown={handlers.onpointerdown}
      onpointermove={handlers.onpointermove}
      onpointerup={handlers.onpointerup}
      onpointercancel={handlers.onpointercancel}
      onwheel={handlers.onwheel}
    >
      <div
        class="absolute top-0 bottom-0 left-1/2 transition-transform duration-150 ease-out"
        style="transform: translateX({-(currentIdx * stepPx)}px);"
      >
        {#each steps as val, idx (val)}
          {@const isCenter = idx === currentIdx}
          <button
            type="button"
            aria-label={`${val} min`}
            onclick={() => onPickIdx(idx)}
            class="absolute top-1/2 -translate-x-1/2 -translate-y-1/2 w-5 h-9 flex items-center justify-center"
            style="left: {idx * stepPx}px;"
          >
            <span
              class="rounded-full transition-all duration-150 {isCenter
                ? 'w-[3px] h-6'
                : val % majorMod === 0
                  ? 'w-[1.5px] h-4 bg-[#6E6E73]'
                  : 'w-[1.5px] h-2.5 bg-[#48484A]'}"
              style={isCenter ? `background-color: ${accentColor};` : undefined}
            ></span>
          </button>
        {/each}
      </div>
    </div>
  </div>
{/snippet}

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="max-w-md mx-auto py-4 px-4 flex flex-col items-center gap-7 min-h-[75vh] justify-between" onclick={() => (taskMenuOpen = false)}>
  <!-- Top centered tabs: Pomo | Stopwatch with orange active underline -->
  <div class="flex flex-col items-center gap-5 w-full">
    <div class="flex items-center justify-center gap-8">
      <button
        type="button"
        onclick={() => switchMode('pomodoro')}
        class="pb-1.5 text-[15px] font-medium transition-colors border-b-2 {mode === 'pomodoro'
          ? 'text-white border-[var(--accent)]'
          : 'text-[#8E8E93] border-transparent hover:text-white'}"
      >
        {i18n.t('focus.tab_pomo')}
      </button>
      <button
        type="button"
        onclick={() => switchMode('stopwatch')}
        class="pb-1.5 text-[15px] font-medium transition-colors border-b-2 {mode === 'stopwatch'
          ? 'text-white border-[var(--accent)]'
          : 'text-[#8E8E93] border-transparent hover:text-white'}"
      >
        {i18n.t('focus.tab_stopwatch')}
      </button>
    </div>

    <!-- Centered Focus task selector trigger + floating transparent borderless dropdown -->
    <div class="relative flex flex-col items-center w-full" onclick={(e) => e.stopPropagation()}>
      <button
        type="button"
        onclick={() => (taskMenuOpen = !taskMenuOpen)}
        class="inline-flex items-center gap-1.5 text-[14.5px] font-medium text-[#E5E5EA] hover:text-white transition-colors"
      >
        <span class="truncate max-w-[260px]">
          {activeTask ? activeTask.title : i18n.t('focus.label')}
        </span>
        <UI_ICONS.ChevronRight
          size={15}
          class="text-[#8E8E93] transition-transform duration-150 {taskMenuOpen ? 'rotate-90' : ''}"
        />
      </button>

      {#if taskMenuOpen}
        <div class="absolute top-full left-1/2 -translate-x-1/2 z-30 mt-2 w-full max-w-[320px] max-h-60 overflow-y-auto flex flex-col gap-0.5 py-1 text-left">
          {#if focusTasks.length === 0}
            <div class="text-center text-xs text-[#8E8E93] py-2">
              {i18n.t('focus.no_tasks')}
            </div>
          {:else}
            {#each focusTasks as item (item.task.id)}
              {@const isSelected = schedulerStore.activeTaskId === item.task.id}
              <button
                type="button"
                onclick={() => selectFocusTask(item.task.id, item.task.task?.durationMin ?? 25)}
                class="w-full flex items-center justify-between gap-2 px-2 py-1.5 text-[13px] transition-colors {isSelected
                  ? 'text-[var(--accent)] font-medium'
                  : item.isOverdue
                    ? 'text-[var(--status-error-text)] hover:text-white'
                    : 'text-[#C7C7CC] hover:text-white'}"
              >
                <span class="truncate">{item.task.title || i18n.t('task_editor.untitled')}</span>
                <span class="font-mono-num text-[11px] opacity-70 shrink-0">
                  {#if item.task.task?.scheduledStartTs && !item.task.task.isAllDay}
                    {fmtTimeShort(item.task.task.scheduledStartTs)}
                  {:else if item.task.task?.durationMin}
                    {item.task.task.durationMin}{i18n.t('duration_modal.min_short')}
                  {/if}
                </span>
              </button>
            {/each}
          {/if}
        </div>
      {/if}
    </div>
  </div>

  <!-- Center Circular Radial Tick-Mark Dial (fades subtly while transparent dropdown is open) -->
  <div class="relative h-64 w-64 flex items-center justify-center transition-opacity duration-150 {taskMenuOpen ? 'opacity-15 pointer-events-none' : 'opacity-100'}">
    <svg viewBox="0 0 240 240" class="h-full w-full">
      {#each ticks as i (i)}
        {@const angleDeg = (i / TICK_COUNT) * 360 - 90}
        {@const isLit = i < litTicks}
        <line
          x1="120"
          y1="14"
          x2="120"
          y2="26"
          stroke={isLit ? 'var(--accent)' : '#323236'}
          stroke-width="2"
          stroke-linecap="round"
          transform="rotate({angleDeg} 120 120)"
          class="transition-colors duration-200"
        />
      {/each}
    </svg>
    <div class="absolute flex flex-col items-center">
      <span class="font-mono-num text-[44px] font-light tracking-wider text-[#F5F5F5] tabular-nums">
        {timeDisplay}
      </span>
    </div>
  </div>

  <!-- Pomo Rulers (shown in Pomo mode, moved from DurationEnergyModal) -->
  {#if mode === 'pomodoro'}
    <div class="w-full rounded-[16px] bg-[#181818] border border-[var(--border-default)] p-3.5 flex flex-col gap-3">
      <div class="flex items-center justify-between gap-2">
        <span class="font-mono-num text-[16px] font-semibold text-[var(--accent)]">
          {pomoCount} pomo
        </span>
        <span class="font-mono-num text-[13px] text-[#8E8E93]">
          {formatMinutes(totalPomoMin)}
        </span>
      </div>

      <div
        role="slider"
        tabindex="0"
        aria-label="Pomodoro count"
        aria-valuemin={1}
        aria-valuemax={12}
        aria-valuenow={pomoCount}
        class="relative h-11 w-full overflow-hidden select-none touch-none cursor-ew-resize"
        onpointerdown={pomoCountHandlers.onpointerdown}
        onpointermove={pomoCountHandlers.onpointermove}
        onpointerup={pomoCountHandlers.onpointerup}
        onpointercancel={pomoCountHandlers.onpointercancel}
        onwheel={pomoCountHandlers.onwheel}
      >
        <div
          class="absolute top-0 bottom-0 left-1/2 transition-transform duration-150 ease-out"
          style="transform: translateX({-(pomoIdx * 24)}px);"
        >
          {#each POMO_COUNTS as n, idx (n)}
            {@const isCenter = idx === pomoIdx}
            <button
              type="button"
              aria-label={`${n} pomo`}
              onclick={() => (pomoIdx = idx)}
              class="absolute top-1/2 -translate-x-1/2 -translate-y-1/2 w-5 h-11 flex items-center justify-center"
              style="left: {idx * 24}px;"
            >
              <span
                class="rounded-full transition-all duration-150 {isCenter
                  ? 'w-[3px] h-8 bg-[var(--accent)] shadow-[0_0_10px_rgba(255,122,0,0.45)]'
                  : idx % 4 === 0
                    ? 'w-[1.5px] h-5 bg-[#6E6E73]'
                    : 'w-[1.5px] h-3.5 bg-[#48484A]'}"
              ></span>
            </button>
          {/each}
        </div>
      </div>

      <div class="flex flex-wrap items-center justify-center gap-1 font-mono-num text-[12.5px]">
        <span class="text-[var(--accent)] font-semibold">{pomoLenMin}×{pomoCount}</span>
        {#if breakBreakdown.shortCount > 0}
          <span class="text-[#8E8E93]">+</span>
          <span class="text-[#38BDF8] font-semibold">{shortBreakMin}×{breakBreakdown.shortCount}</span>
        {/if}
        {#if breakBreakdown.longCount > 0}
          <span class="text-[#8E8E93]">+</span>
          <span class="text-[#4B8BFF] font-semibold">{longBreakMin}×{breakBreakdown.longCount}</span>
        {/if}
        <span class="text-[#8E8E93]">= {formatMinutes(totalPomoMin)}</span>
      </div>

      <div class="border-t border-[var(--border-default)] pt-2">
        <button
          type="button"
          onclick={() => (showAdvanced = !showAdvanced)}
          class="w-full flex items-center justify-between py-0.5 text-[12.5px] text-[var(--text-secondary)] hover:text-white"
        >
          <span>{i18n.t('duration_modal.advanced')}</span>
          {#if showAdvanced}
            <UI_ICONS.ChevronUp size={15} />
          {:else}
            <UI_ICONS.ChevronDown size={15} />
          {/if}
        </button>

        {#if showAdvanced}
          <div class="mt-2.5 flex flex-col gap-3">
            {@render pomoSubRuler(
              i18n.t('duration_modal.pomo_duration'),
              `${pomoLenMin} ${i18n.t('duration_modal.min_word')}`,
              `1 ${i18n.t('duration_modal.pomo_unit')}`,
              false,
              () => {},
              POMO_LEN_STEPS,
              pomoLenIdx,
              20,
              'var(--accent)',
              15,
              pomoLenHandlers,
              (idx) => {
                pomoLenIdx = idx;
                if (mode === 'pomodoro' && !schedulerStore.isRunning) {
                  schedulerStore.selectTask(schedulerStore.activeTaskId, POMO_LEN_STEPS[idx] ?? 25);
                }
              },
            )}

            {@render pomoSubRuler(
              i18n.t('duration_modal.short_break'),
              `${shortBreakMin} ${i18n.t('duration_modal.min_word')}`,
              i18n.t('duration_modal.after_pomo', { count: shortEvery }),
              true,
              () => (shortEvery = shortEvery >= 4 ? 1 : shortEvery + 1),
              SHORT_BREAK_STEPS,
              shortMinIdx,
              18,
              '#38BDF8',
              5,
              shortBreakHandlers,
              (idx) => (shortMinIdx = idx),
            )}

            {@render pomoSubRuler(
              i18n.t('duration_modal.long_break'),
              `${longBreakMin} ${i18n.t('duration_modal.min_word')}`,
              i18n.t('duration_modal.after_pomo', { count: longEvery }),
              true,
              () => (longEvery = longEvery >= 6 ? 2 : longEvery + 1),
              LONG_BREAK_STEPS,
              longMinIdx,
              22,
              '#4B8BFF',
              15,
              longBreakHandlers,
              (idx) => (longMinIdx = idx),
            )}
          </div>
        {/if}
      </div>
    </div>
  {/if}

  <!-- Bottom primary action button (+ subtle Finish / Reset only when session has progress) -->
  <div class="pb-4 flex flex-col items-center gap-2.5">
    {#if schedulerStore.isRunning}
      <button
        type="button"
        onclick={() => schedulerStore.pauseTimer()}
        class="rounded-full bg-[#1C1C1E] border border-[var(--accent)] text-[var(--accent)] px-12 py-3.5 text-[15px] font-semibold transition-all hover:brightness-110"
      >
        {i18n.t('focus.pause')}
      </button>
    {:else}
      <button
        type="button"
        onclick={() => schedulerStore.startTimer()}
        class="rounded-full bg-[var(--accent)] text-[var(--on-accent)] px-12 py-3.5 text-[15px] font-semibold transition-all hover:brightness-110"
      >
        {i18n.t('focus.begin')}
      </button>
    {/if}

    {#if hasSessionProgress}
      <div class="flex items-center gap-5 text-[12.5px]">
        <button
          type="button"
          onclick={() => schedulerStore.finishSession()}
          class="text-[#6BD968] hover:brightness-110 font-medium transition-colors"
        >
          {i18n.t('focus.finish_session')}
        </button>
        <button
          type="button"
          onclick={() => schedulerStore.resetTimer()}
          class="text-[#8E8E93] hover:text-white transition-colors"
        >
          {i18n.t('common.reset')}
        </button>
      </div>
    {/if}
  </div>
</div>
