<script lang="ts">
  import { untrack } from 'svelte';
  import { slide } from 'svelte/transition';
  import type { ReminderInfo } from '$lib/domain/types';
  import { appStore } from '$lib/application/appStore.svelte';
  import { formatTimezoneSummary } from '$lib/domain/timezones';
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import ConfirmClearModal from './ConfirmClearModal.svelte';
  import TimeDurationModal from './TimeDurationModal.svelte';
  import TimezonePickerModal from './TimezonePickerModal.svelte';
  import NotificationsModal from './NotificationsModal.svelte';
  import RepeatPickerModal from './RepeatPickerModal.svelte';

  export interface DateDurationResult {
    deadlineTs: number | null;
    scheduledStartTs: number | null;
    scheduledEndTs: number | null;
    rangeEndTs: number | null;
    isAllDay: boolean;
    hasFixedTime: boolean;
    reminders: ReminderInfo[];
    repeatRule: string;
    timezone: string;
    timeMode: 'fixed' | 'floating';
  }

  interface Props {
    initialDeadlineTs?: number | null;
    initialScheduledStartTs?: number | null;
    initialScheduledEndTs?: number | null;
    initialRangeEndTs?: number | null;
    initialIsAllDay?: boolean;
    initialHasFixedTime?: boolean;
    initialReminders?: ReminderInfo[];
    initialRepeatRule?: string;
    initialTimezone?: string;
    initialTimeMode?: 'fixed' | 'floating';
    onChange?: (res: DateDurationResult) => void;
    onApply: (res: DateDurationResult) => void;
    onClose: () => void;
  }

  let {
    initialDeadlineTs = null,
    initialScheduledStartTs = null,
    initialScheduledEndTs = null,
    initialRangeEndTs = null,
    initialIsAllDay = false,
    initialHasFixedTime = false,
    initialReminders = [],
    initialRepeatRule = 'none',
    initialTimezone = 'Europe/Kyiv',
    initialTimeMode = 'fixed',
    onChange,
    onApply,
    onClose,
  }: Props = $props();

  function toDayStartMs(tsSec: number): number {
    const dt = new Date(tsSec * 1000);
    return new Date(dt.getFullYear(), dt.getMonth(), dt.getDate()).getTime();
  }

  function todayStartMs(): number {
    const now = new Date();
    return new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  }

  const initBaseTs = untrack(() => initialScheduledStartTs ?? initialDeadlineTs);
  const initMonthDate = untrack(() => (initBaseTs ? new Date(initBaseTs * 1000) : new Date()));

  let viewYear = $state(initMonthDate.getFullYear());
  let viewMonth = $state(initMonthDate.getMonth());

  let rangeStartMs = $state<number | null>(
    untrack(() => (initBaseTs ? toDayStartMs(initBaseTs) : null)),
  );
  let rangeEndMs = $state<number | null>(
    untrack(() => {
      if (initialRangeEndTs) return toDayStartMs(initialRangeEndTs);
      if (initBaseTs) return toDayStartMs(initBaseTs);
      return null;
    }),
  );

  let hasTime = $state(
    untrack(() => Boolean(!initialIsAllDay && (initialHasFixedTime || initialScheduledStartTs))),
  );
  let startMin = $state(
    untrack(() => {
      const ref = initialScheduledStartTs ?? initialDeadlineTs;
      if (!ref) return 17 * 60;
      const dt = new Date(ref * 1000);
      return dt.getHours() * 60 + dt.getMinutes();
    }),
  );
  let endMin = $state(
    untrack(() => {
      if (initialScheduledEndTs) {
        const dt = new Date(initialScheduledEndTs * 1000);
        return Math.max(startMin + 15, dt.getHours() * 60 + dt.getMinutes());
      }
      return Math.min(1440, startMin + 60);
    }),
  );

  let isAllDay = $state(untrack(() => initialIsAllDay));
  let reminders = $state<ReminderInfo[]>(untrack(() => [...initialReminders]));
  let repeatRule = $state(untrack(() => initialRepeatRule));
  let timezone = $state(untrack(() => initialTimezone || 'Europe/Kyiv'));
  let timeMode = $state<'fixed' | 'floating'>(untrack(() => initialTimeMode));

  let tzExpanded = $state(false);
  let activeSubModal = $state<'none' | 'duration' | 'timezone' | 'notifications' | 'repeat'>('none');
  let showConfirmClearAll = $state(false);

  // Drag range selection
  let draggingRange = false;
  let dragAnchorMs: number | null = null;

  const isRange = $derived(
    rangeStartMs !== null && rangeEndMs !== null && rangeStartMs !== rangeEndMs,
  );

  const locMap: Record<string, string> = { uk: 'uk-UA', ru: 'ru-RU', en: 'en-US' };
  const loc = $derived(locMap[i18n.locale] ?? 'uk-UA');
  const weekDays = $derived(i18n.weekDayLabels());

  const monthTitle = $derived.by(() => {
    const dt = new Date(viewYear, viewMonth, 1);
    return new Intl.DateTimeFormat(loc, { month: 'long', year: 'numeric' })
      .format(dt)
      .replace(/\s*р\.$/i, '')
      .replace(/\s*г\.$/i, '');
  });

  function isoWeekNumber(dt: Date): number {
    const tmp = new Date(Date.UTC(dt.getFullYear(), dt.getMonth(), dt.getDate()));
    const dayNum = tmp.getUTCDay() || 7;
    tmp.setUTCDate(tmp.getUTCDate() + 4 - dayNum);
    const yearStart = new Date(Date.UTC(tmp.getUTCFullYear(), 0, 1));
    return Math.ceil((((tmp.getTime() - yearStart.getTime()) / 86_400_000) + 1) / 7);
  }

  interface CalendarCell {
    dayMs: number;
    dayNum: number;
    inCurrentMonth: boolean;
    weekNum: number | null;
  }

  const calendarCells = $derived.by<CalendarCell[]>(() => {
    const firstOfMonth = new Date(viewYear, viewMonth, 1);
    const offset = (firstOfMonth.getDay() + 6) % 7; // Monday = 0
    const gridStart = new Date(viewYear, viewMonth, 1 - offset);
    const totalCells = 42; // clean 6-week Stitch grid
    const cells: CalendarCell[] = [];
    for (let i = 0; i < totalCells; i++) {
      const dt = new Date(gridStart.getFullYear(), gridStart.getMonth(), gridStart.getDate() + i);
      cells.push({
        dayMs: dt.getTime(),
        dayNum: dt.getDate(),
        inCurrentMonth: dt.getMonth() === viewMonth && dt.getFullYear() === viewYear,
        weekNum: i % 7 === 0 ? isoWeekNumber(dt) : null,
      });
    }
    return cells;
  });

  function buildResult(): DateDurationResult {
    if (rangeStartMs === null) {
      return {
        deadlineTs: null,
        scheduledStartTs: null,
        scheduledEndTs: null,
        rangeEndTs: null,
        isAllDay: false,
        hasFixedTime: false,
        reminders,
        repeatRule,
        timezone,
        timeMode,
      };
    }

    const sDate = new Date(rangeStartMs);
    const eDate = new Date(rangeEndMs ?? rangeStartMs);

    const startHr = hasTime ? Math.floor(startMin / 60) : 9;
    const startMn = hasTime ? startMin % 60 : 0;
    const endHr = hasTime ? Math.floor(endMin / 60) : 18;
    const endMn = hasTime ? endMin % 60 : 0;

    const startTs = Math.floor(
      new Date(sDate.getFullYear(), sDate.getMonth(), sDate.getDate(), startHr, startMn, 0).getTime() /
        1000,
    );
    const endTs = Math.floor(
      new Date(eDate.getFullYear(), eDate.getMonth(), eDate.getDate(), endHr, endMn, 0).getTime() /
        1000,
    );

    const multiDay = rangeEndMs !== null && rangeEndMs !== rangeStartMs;
    return {
      deadlineTs: startTs,
      scheduledStartTs: hasTime && !isAllDay ? startTs : null,
      scheduledEndTs: hasTime && !isAllDay ? endTs : null,
      rangeEndTs: multiDay ? endTs : null,
      isAllDay: !multiDay && isAllDay,
      hasFixedTime: hasTime && !isAllDay,
      reminders,
      repeatRule,
      timezone,
      timeMode,
    };
  }

  function emitHot() {
    onChange?.(buildResult());
  }

  function prevMonth() {
    if (viewMonth === 0) {
      viewMonth = 11;
      viewYear--;
    } else {
      viewMonth--;
    }
  }

  function nextMonth() {
    if (viewMonth === 11) {
      viewMonth = 0;
      viewYear++;
    } else {
      viewMonth++;
    }
  }

  function applyQuickPreset(daysOffset: number, withMorningTime = false) {
    const base = new Date();
    const target = new Date(base.getFullYear(), base.getMonth(), base.getDate() + daysOffset);
    const ms = target.getTime();
    rangeStartMs = ms;
    rangeEndMs = ms;
    viewYear = target.getFullYear();
    viewMonth = target.getMonth();
    if (withMorningTime) {
      isAllDay = false;
      hasTime = true;
      startMin = 9 * 60;
      endMin = 10 * 60;
    }
    emitHot();
  }

  function handleDayPointerDown(e: PointerEvent, cell: CalendarCell) {
    draggingRange = true;
    dragAnchorMs = cell.dayMs;
    rangeStartMs = cell.dayMs;
    rangeEndMs = cell.dayMs;
    (e.currentTarget as HTMLElement).releasePointerCapture?.(e.pointerId);
  }

  function handleGridPointerMove(e: PointerEvent) {
    if (!draggingRange || dragAnchorMs === null) return;
    const el = document.elementFromPoint(e.clientX, e.clientY)?.closest('[data-day-ms]');
    const attr = el?.getAttribute('data-day-ms');
    if (!attr) return;
    const hoveredMs = Number(attr);
    if (Number.isNaN(hoveredMs)) return;
    if (hoveredMs >= dragAnchorMs) {
      rangeStartMs = dragAnchorMs;
      rangeEndMs = hoveredMs;
    } else {
      rangeStartMs = hoveredMs;
      rangeEndMs = dragAnchorMs;
    }
  }

  function finishGridDrag() {
    if (!draggingRange) return;
    draggingRange = false;
    dragAnchorMs = null;
    if (isRange) {
      isAllDay = false;
    }
    emitHot();
  }

  function fmtTime(min: number): string {
    const c = Math.min(1439, Math.max(0, min));
    const h = Math.floor(c / 60);
    const m = c % 60;
    return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`;
  }

  function fmtDurWords(min: number): string {
    const h = Math.floor(min / 60);
    const m = min % 60;
    const hw = i18n.t('duration_modal.hour_word');
    const mw = i18n.t('duration_modal.min_word');
    if (h > 0 && m > 0) return `${h} ${hw} ${m} ${mw}`;
    if (h > 0) return `${h} ${hw}`;
    return `${m} ${mw}`;
  }

  function formatShortDay(ms: number | null): string {
    const dt = ms ? new Date(ms) : new Date();
    return new Intl.DateTimeFormat(loc, { day: 'numeric', month: 'short' }).format(dt);
  }

  function formatDurationHeaderDate(): string {
    const dt = rangeStartMs ? new Date(rangeStartMs) : new Date();
    return new Intl.DateTimeFormat(loc, { weekday: 'short', day: 'numeric', month: 'short' }).format(dt);
  }

  const rangeSpanText = $derived.by(() => {
    if (!rangeStartMs || !rangeEndMs) return '';
    const days = Math.round((rangeEndMs - rangeStartMs) / 86_400_000);
    const diffMin = Math.max(0, endMin - startMin);
    const timePart = hasTime && diffMin > 0 ? ` ${fmtDurWords(diffMin)}` : '';
    return `${i18n.t('date_sheet.days_count', { days })}${timePart}`;
  });

  const notifSummary = $derived.by(() => {
    if (reminders.length === 0) return i18n.t('date_sheet.notif.none');
    if (reminders.length > 1) return i18n.t('date_sheet.notif.count', { count: reminders.length });
    const off = reminders[0].offsetMinutes;
    if (off === 0) return i18n.t('date_sheet.notif.at_time');
    if (off === 5) return i18n.t('date_sheet.notif.5m');
    if (off === 30) return i18n.t('date_sheet.notif.30m');
    if (off === 60) return i18n.t('date_sheet.notif.1h');
    if (off === 1440) return i18n.t('date_sheet.notif.1d');
    if (off === -1) return i18n.t('date_sheet.notif.at_end');
    return i18n.t('date_sheet.notif.count', { count: 1 });
  });

  const repeatSummary = $derived.by(() => {
    if (!repeatRule || repeatRule === 'none') return i18n.t('date_sheet.rep.none');
    if (repeatRule.startsWith('custom:')) {
      const [, count, unit] = repeatRule.split(':');
      return i18n.t('repeat.custom_label', {
        count,
        unit: i18n.t(`repeat.unit_${unit || 'days'}`),
      });
    }
    return i18n.t(`date_sheet.rep.${repeatRule}`);
  });

  const isTodaySelected = $derived(
    rangeStartMs !== null && !isRange && rangeStartMs === todayStartMs(),
  );
</script>

<svelte:window onpointerup={finishGridDrag} />

<!-- Backdrop + Responsive Container (Centered Modal on Desktop, Bottom Sheet on Mobile) -->
<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="fixed inset-0 z-[70] bg-black/75 flex justify-center {appStore.isDesktop ? 'items-center p-4' : 'items-end'}"
  onclick={() => onApply(buildResult())}
>
  <div
    class="w-full {appStore.isDesktop
      ? 'max-w-[400px] rounded-[22px] border animate-modal-pop'
      : 'max-w-lg rounded-t-[22px] border-t border-x animate-sheet-up'} bg-[#141414] border-[var(--border-default)] p-4 pb-5 max-h-[90vh] overflow-y-auto flex flex-col gap-3 shadow-2xl"
    onclick={(e) => e.stopPropagation()}
  >
    {#if !appStore.isDesktop}
      <div class="mx-auto h-1 w-10 rounded-full bg-[var(--border-default)]"></div>
    {/if}

    <!-- Header: [X] [Cal Icon] Дата & Длительность (left-aligned) ... [✓] -->
    <div class="flex items-center justify-between gap-2">
      <div class="flex items-center gap-2.5 min-w-0">
        <button
          type="button"
          onclick={onClose}
          aria-label={i18n.t('common.cancel')}
          class="h-8 w-8 rounded-full text-[var(--text-secondary)] hover:text-white inline-flex items-center justify-center shrink-0"
        >
          <UI_ICONS.X size={18} />
        </button>
        <UI_ICONS.Calendar size={17} class="text-[var(--accent)] shrink-0" />
        <div class="font-headline text-[16px] font-semibold text-[var(--text-primary)] truncate">
          <span>{i18n.t('date_sheet.title_left')}</span>
          <span class="text-[var(--accent)] mx-1">&amp;</span>
          <span>{i18n.t('date_sheet.title_right')}</span>
        </div>
      </div>

      <button
        type="button"
        onclick={() => onApply(buildResult())}
        aria-label={i18n.t('common.done')}
        class="h-8 w-8 rounded-full text-[var(--accent)] hover:bg-[var(--accent-tint)] inline-flex items-center justify-center shrink-0"
      >
        <UI_ICONS.Check size={19} />
      </button>
    </div>

    <!-- 5 Quick-Date Preset Icons -->
    <div class="grid grid-cols-5 items-center py-0.5">
      <!-- 1. Today Morning (Sunrise) -->
      <button
        type="button"
        aria-label="Morning"
        onclick={() => applyQuickPreset(0, true)}
        class="h-9 flex items-center justify-center text-[var(--text-secondary)] hover:text-[var(--accent)] transition-colors"
      >
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
          <path d="M12 3v3M5.6 7.6l2.1 2.1M18.4 7.6l-2.1 2.1M3 16h18M7 16a5 5 0 0 1 10 0" />
          <path d="M6 19h12" opacity="0.65" />
        </svg>
      </button>
      <!-- 2. Today (Sun) -->
      <button
        type="button"
        aria-label={i18n.t('scheduler.today_section')}
        onclick={() => applyQuickPreset(0, false)}
        class="h-9 flex items-center justify-center transition-colors {isTodaySelected
          ? 'text-[var(--accent)]'
          : 'text-[var(--text-secondary)] hover:text-[var(--accent)]'}"
      >
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
          <circle cx="12" cy="12" r="4" />
          <path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" />
        </svg>
      </button>
      <!-- 3. Tomorrow (Sunset / Evening) -->
      <button
        type="button"
        aria-label="Tomorrow"
        onclick={() => applyQuickPreset(1, false)}
        class="h-9 flex items-center justify-center text-[var(--text-secondary)] hover:text-[var(--accent)] transition-colors"
      >
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
          <path d="M12 10V4m0 0l-2.5 2.5M12 4l2.5 2.5M3 17h18M7 17a5 5 0 0 1 10 0" />
          <path d="M6 20h12" opacity="0.65" />
        </svg>
      </button>
      <!-- 4. +7 Days -->
      <button
        type="button"
        aria-label="+7"
        onclick={() => applyQuickPreset(7, false)}
        class="h-9 flex items-center justify-center text-[var(--text-secondary)] hover:text-[var(--accent)] transition-colors"
      >
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
          <rect x="3" y="5" width="18" height="16" rx="3" />
          <path d="M8 3v4M16 3v4M8 14h4m-2-2v4M14 12h3l-2 5" />
        </svg>
      </button>
      <!-- 5. Next Week Arrow -->
      <button
        type="button"
        aria-label="Next"
        onclick={() => applyQuickPreset(14, false)}
        class="h-9 flex items-center justify-center text-[var(--text-secondary)] hover:text-[var(--accent)] transition-colors"
      >
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
          <rect x="3" y="5" width="18" height="16" rx="3" />
          <path d="M8 3v4M16 3v4M8 14h8m-3-3l3 3-3 3" />
        </svg>
      </button>
    </div>

    <!-- Month Navigation (no background box!) -->
    <div class="flex items-center justify-between px-1">
      <span class="text-[14.5px] font-semibold text-[var(--text-primary)] capitalize">{monthTitle}</span>
      <div class="flex items-center gap-2">
        <button
          type="button"
          onclick={prevMonth}
          aria-label="Previous month"
          class="h-7 w-7 rounded-lg text-[var(--text-secondary)] hover:text-white inline-flex items-center justify-center"
        >
          <UI_ICONS.ChevronLeft size={16} />
        </button>
        <button
          type="button"
          onclick={nextMonth}
          aria-label="Next month"
          class="h-7 w-7 rounded-lg text-[var(--text-secondary)] hover:text-white inline-flex items-center justify-center"
        >
          <UI_ICONS.ChevronRight size={16} />
        </button>
      </div>
    </div>

    <!-- Borderless Background-less Calendar Grid with W50/W51 & Press-Drag Range -->
    <div class="select-none touch-none" onpointermove={handleGridPointerMove}>
      <div class="grid grid-cols-7 text-center mb-1.5">
        {#each weekDays as wd}
          <span class="text-[11px] font-medium text-[#8E8E93] lowercase">{wd}</span>
        {/each}
      </div>

      <div class="grid grid-cols-7 gap-y-1 text-center">
        {#each calendarCells as cell (cell.dayMs)}
          {@const isStart = rangeStartMs !== null && cell.dayMs === rangeStartMs}
          {@const isEnd = rangeEndMs !== null && cell.dayMs === rangeEndMs}
          {@const inBetween =
            rangeStartMs !== null &&
            rangeEndMs !== null &&
            cell.dayMs > rangeStartMs &&
            cell.dayMs < rangeEndMs}
          <div
            data-day-ms={cell.dayMs}
            class="relative flex flex-col items-center justify-center py-0.5"
          >
            <!-- Continuous range highlight band between start & end -->
            {#if isRange && (inBetween || isStart || isEnd)}
              <span
                aria-hidden="true"
                class="absolute top-0.5 h-9 bg-white/[0.08] pointer-events-none {isStart
                  ? 'left-1/2 right-0'
                  : isEnd
                    ? 'left-0 right-1/2'
                    : 'inset-x-0'}"
              ></span>
            {/if}

            <button
              type="button"
              onpointerdown={(e) => handleDayPointerDown(e, cell)}
              class="relative z-10 h-9 w-9 rounded-full text-[13.5px] font-mono-num flex items-center justify-center transition-colors {isStart || isEnd
                ? 'bg-[var(--accent)] text-black font-bold'
                : cell.inCurrentMonth
                  ? 'text-[var(--text-primary)] hover:bg-white/10'
                  : 'text-[#555]'}"
            >
              {cell.dayNum}
            </button>

            {#if cell.weekNum !== null}
              <span class="text-[9.5px] font-mono-num text-[#6E6E73] leading-none mt-0.5">
                W{cell.weekNum}
              </span>
            {:else}
              <span class="text-[9.5px] leading-none mt-0.5 opacity-0">·</span>
            {/if}
          </div>
        {/each}
      </div>
    </div>

    <!-- Darker Duration & Time Card (#101010) -->
    <div class="rounded-[16px] bg-[#101010] border border-[var(--border-default)] px-3.5 py-2.5 flex flex-col gap-2.5">
      {#if !isRange}
        <!-- Single-day mode: Duration + Clear X, then All Day switch -->
        <div class="flex items-center justify-between gap-2">
          <button
            type="button"
            onclick={() => {
              if (!rangeStartMs) rangeStartMs = rangeEndMs = todayStartMs();
              isAllDay = false;
              activeSubModal = 'duration';
            }}
            class="flex items-center gap-2.5 text-left min-w-0 flex-1"
          >
            <UI_ICONS.Clock size={17} class="text-[var(--accent)] shrink-0" />
            <div class="flex flex-col min-w-0">
              <span class="text-[13.5px] text-[var(--text-primary)] font-medium leading-tight">
                {i18n.t('date_sheet.duration_label')}
              </span>
              {#if hasTime && !isAllDay}
                <span class="text-[11.5px] text-[#8E8E93] leading-tight mt-0.5">
                  {fmtDurWords(Math.max(15, endMin - startMin))}
                </span>
              {/if}
            </div>
          </button>

          <div class="flex items-center gap-2 shrink-0">
            <button
              type="button"
              onclick={() => {
                if (!rangeStartMs) rangeStartMs = rangeEndMs = todayStartMs();
                isAllDay = false;
                activeSubModal = 'duration';
              }}
              class="text-[13px] font-mono-num {hasTime && !isAllDay
                ? 'text-[var(--accent)] font-medium'
                : 'text-[#8E8E93]'}"
            >
              {#if hasTime && !isAllDay}
                {fmtTime(startMin)} - {fmtTime(endMin)}
              {:else}
                {i18n.t('date_sheet.pick_time')}
              {/if}
            </button>

            {#if hasTime && !isAllDay}
              <button
                type="button"
                aria-label={i18n.t('common.clear')}
                onclick={() => {
                  hasTime = false;
                  emitHot();
                }}
                class="h-6 w-6 rounded-full text-[#8E8E93] hover:text-white inline-flex items-center justify-center"
              >
                <UI_ICONS.X size={14} />
              </button>
            {/if}
          </div>
        </div>

        <div class="border-t border-[var(--border-default)] pt-2.5 flex items-center justify-between">
          <span class="text-[13.5px] text-[var(--text-primary)]">{i18n.t('date_sheet.all_day')}</span>
          <button
            type="button"
            role="switch"
            aria-checked={isAllDay}
            aria-label={i18n.t('date_sheet.all_day')}
            onclick={() => {
              if (!rangeStartMs) rangeStartMs = rangeEndMs = todayStartMs();
              isAllDay = !isAllDay;
              if (isAllDay) hasTime = false;
              emitHot();
            }}
            class="h-6 w-11 rounded-full transition-colors p-0.5 flex items-center {isAllDay
              ? 'bg-[var(--accent)] justify-end'
              : 'bg-[#2C2C2E] justify-start'}"
          >
            <span class="h-5 w-5 rounded-full bg-white shadow"></span>
          </button>
        </div>
      {:else}
        <!-- Range mode (NO "Весь день" toggle!): Начало -> span -> Конец -->
        <div class="flex items-center justify-between">
          <span class="inline-flex items-center gap-2 text-[13px] text-[#8E8E93]">
            <UI_ICONS.Clock size={16} class="text-[var(--accent)]" />
            <span>{i18n.t('date_sheet.duration_label')}</span>
          </span>
          {#if hasTime}
            <button
              type="button"
              aria-label={i18n.t('common.clear')}
              onclick={() => {
                hasTime = false;
                emitHot();
              }}
              class="h-6 w-6 rounded-full text-[#8E8E93] hover:text-white inline-flex items-center justify-center"
            >
              <UI_ICONS.X size={14} />
            </button>
          {/if}
        </div>

        <!-- Start row -->
        <button
          type="button"
          onclick={() => (activeSubModal = 'duration')}
          class="w-full flex items-center justify-between text-[13.5px] py-0.5"
        >
          <span class="inline-flex items-center gap-2 text-[var(--text-primary)]">
            <UI_ICONS.Play size={13} class="text-[#8E8E93]" />
            <span>{i18n.t('date_sheet.start')}</span>
          </span>
          <span class="font-mono-num text-[var(--accent)]">
            {formatShortDay(rangeStartMs)}{hasTime ? `, ${fmtTime(startMin)}` : ''}
          </span>
        </button>

        <!-- Centered span divider -->
        <div class="flex items-center gap-2">
          <div class="flex-1 border-t border-[var(--border-default)]"></div>
          <span class="text-[11px] font-mono-num text-[#8E8E93]">{rangeSpanText}</span>
          <div class="flex-1 border-t border-[var(--border-default)]"></div>
        </div>

        <!-- End row -->
        <button
          type="button"
          onclick={() => (activeSubModal = 'duration')}
          class="w-full flex items-center justify-between text-[13.5px] py-0.5"
        >
          <span class="inline-flex items-center gap-2 text-[var(--text-primary)]">
            <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="#8E8E93" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <path d="M4 15s1-1 4-1 5 2 8 2 4-1 4-1V3s-1 1-4 1-5-2-8-2-4 1-4 1z" />
              <line x1="4" y1="22" x2="4" y2="15" />
            </svg>
            <span>{i18n.t('date_sheet.end')}</span>
          </span>
          <span class="font-mono-num text-[var(--accent)]">
            {formatShortDay(rangeEndMs)}{hasTime ? `, ${fmtTime(endMin)}` : ''}
          </span>
        </button>
      {/if}
    </div>

    <!-- Collapsible Timezone Section -->
    <div class="flex flex-col items-center">
      <button
        type="button"
        onclick={() => (tzExpanded = !tzExpanded)}
        class="inline-flex items-center gap-1.5 text-[12.5px] text-[#8E8E93] hover:text-[var(--text-primary)] py-1 transition-colors"
      >
        <span>{formatTimezoneSummary(timezone, i18n.locale)}</span>
        <UI_ICONS.ChevronDown
          size={14}
          class="transition-transform duration-180 {tzExpanded ? 'rotate-180' : ''}"
        />
      </button>

      {#if tzExpanded}
        <div transition:slide={{ duration: 180 }} class="w-full flex flex-col gap-2 pt-2 px-1">
          <!-- 1. Fixed Timezone -->
          <div class="flex items-center justify-between gap-2">
            <button
              type="button"
              onclick={() => {
                timeMode = 'fixed';
                emitHot();
                activeSubModal = 'timezone';
              }}
              class="flex items-start gap-2.5 text-left flex-1 min-w-0"
            >
              <span
                class="mt-0.5 h-4.5 w-4.5 rounded-full border-[1.8px] flex items-center justify-center shrink-0"
                style="border-color: {timeMode === 'fixed' ? 'var(--accent)' : '#6E6E73'};"
              >
                {#if timeMode === 'fixed'}
                  <span class="h-2.5 w-2.5 rounded-full bg-[var(--accent)]"></span>
                {/if}
              </span>
              <span class="flex flex-col min-w-0">
                <span class="text-[13.5px] text-[var(--text-primary)] font-medium">
                  {i18n.t('date_sheet.tz_fixed')}
                </span>
                <span class="text-[11.5px] text-[#8E8E93] truncate">
                  {formatTimezoneSummary(timezone, i18n.locale)}
                </span>
              </span>
            </button>
            <button
              type="button"
              aria-label={i18n.t('date_sheet.timezone')}
              onclick={() => (activeSubModal = 'timezone')}
              class="text-[#8E8E93] hover:text-white p-1"
            >
              <UI_ICONS.ChevronRight size={15} />
            </button>
          </div>

          <!-- 2. Floating Time (TickTick style: wall-clock stays identical if device tz shifts) -->
          <button
            type="button"
            onclick={() => {
              timeMode = 'floating';
              emitHot();
            }}
            class="flex items-start gap-2.5 text-left w-full"
          >
            <span
              class="mt-0.5 h-4.5 w-4.5 rounded-full border-[1.8px] flex items-center justify-center shrink-0"
              style="border-color: {timeMode === 'floating' ? 'var(--accent)' : '#6E6E73'};"
            >
              {#if timeMode === 'floating'}
                <span class="h-2.5 w-2.5 rounded-full bg-[var(--accent)]"></span>
              {/if}
            </span>
            <span class="flex flex-col min-w-0">
              <span class="text-[13.5px] text-[var(--text-primary)] font-medium">
                {i18n.t('date_sheet.tz_floating')}
              </span>
              <span class="text-[11.5px] text-[#8E8E93] leading-snug">
                {i18n.t('date_sheet.tz_floating_desc')}
              </span>
            </span>
          </button>
        </div>
      {/if}
    </div>

    <!-- Notifications & Repeat Card -->
    <div class="rounded-[16px] bg-[#101010] border border-[var(--border-default)] divide-y divide-[var(--border-default)]">
      <button
        type="button"
        onclick={() => (activeSubModal = 'notifications')}
        class="w-full px-3.5 py-2.5 flex items-center justify-between text-[13.5px] hover:bg-[#191919] transition-colors rounded-t-[16px]"
      >
        <span class="flex items-center gap-2 text-[var(--text-primary)]">
          <UI_ICONS.AlarmClock size={15} class="text-[#8E8E93]" />
          {i18n.t('date_sheet.notifications')}
        </span>
        <span class="text-[#8E8E93] flex items-center gap-1">
          <span>{notifSummary}</span>
          <UI_ICONS.ChevronRight size={14} />
        </span>
      </button>

      <button
        type="button"
        onclick={() => (activeSubModal = 'repeat')}
        class="w-full px-3.5 py-2.5 flex items-center justify-between text-[13.5px] hover:bg-[#191919] transition-colors rounded-b-[16px]"
      >
        <span class="flex items-center gap-2 text-[var(--text-primary)]">
          <UI_ICONS.Repeat size={15} class="text-[#8E8E93]" />
          {i18n.t('date_sheet.repeat')}
        </span>
        <span class="text-[#8E8E93] flex items-center gap-1">
          <span>{repeatSummary}</span>
          <UI_ICONS.ChevronRight size={14} />
        </span>
      </button>
    </div>

    <!-- Bottom Red Clear Button (clears entire date/time/notif/repeat) -->
    <div class="flex justify-center pt-1">
      <button
        type="button"
        onclick={() => (showConfirmClearAll = true)}
        class="text-[13.5px] font-medium text-[#EF4444] hover:underline py-1 px-4"
      >
        {i18n.t('common.clear')}
      </button>
    </div>
  </div>
</div>

{#if activeSubModal === 'duration'}
  <TimeDurationModal
    dateLabel={formatDurationHeaderDate()}
    initialStartMin={startMin}
    initialEndMin={endMin}
    onChange={(range) => {
      startMin = range.startMin;
      endMin = range.endMin;
      hasTime = true;
      isAllDay = false;
      emitHot();
    }}
    onClear={() => {
      hasTime = false;
      activeSubModal = 'none';
      emitHot();
    }}
    onClose={() => (activeSubModal = 'none')}
  />
{:else if activeSubModal === 'timezone'}
  <TimezonePickerModal
    value={timezone}
    onChange={(tz) => {
      timezone = tz;
      timeMode = 'fixed';
      emitHot();
    }}
    onClose={() => (activeSubModal = 'none')}
  />
{:else if activeSubModal === 'notifications'}
  <NotificationsModal
    initialReminders={reminders}
    targetDateTs={buildResult().deadlineTs}
    onChange={(next) => {
      reminders = next;
      emitHot();
    }}
    onClose={() => (activeSubModal = 'none')}
  />
{:else if activeSubModal === 'repeat'}
  <RepeatPickerModal
    initialRule={repeatRule}
    anchorDateTs={buildResult().deadlineTs}
    onChange={(next) => {
      repeatRule = next;
      emitHot();
    }}
    onClose={() => (activeSubModal = 'none')}
  />
{/if}

{#if showConfirmClearAll}
  <ConfirmClearModal
    onCancel={() => (showConfirmClearAll = false)}
    onConfirm={() => {
      rangeStartMs = null;
      rangeEndMs = null;
      hasTime = false;
      isAllDay = false;
      reminders = [];
      repeatRule = 'none';
      showConfirmClearAll = false;
      emitHot();
    }}
  />
{/if}
