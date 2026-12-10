<script lang="ts">
  import { untrack } from 'svelte';
  import { budgetStore } from '$lib/application/budgetStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';

  function dayStartMs(tsSec: number | null): number | null {
    if (!tsSec) return null;
    const d = new Date(tsSec * 1000);
    return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  }

  const initStart = untrack(() => dayStartMs(budgetStore.rangeStartTs));
  const initEnd = untrack(() => dayStartMs(budgetStore.rangeEndTs));
  const initDate = untrack(() => (initStart ? new Date(initStart) : new Date()));

  let viewYear = $state(initDate.getFullYear());
  let viewMonth = $state(initDate.getMonth());
  let selStartMs = $state<number | null>(initStart);
  let selEndMs = $state<number | null>(initEnd);
  let dragging = false;
  let dragAnchorMs: number | null = null;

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

  const calendarCells = $derived.by(() => {
    const first = new Date(viewYear, viewMonth, 1);
    const offset = (first.getDay() + 6) % 7; // Monday = 0
    const startCell = new Date(viewYear, viewMonth, 1 - offset);
    const cells: { day: number; ms: number; inMonth: boolean }[] = [];
    for (let i = 0; i < 42; i++) {
      const d = new Date(startCell.getFullYear(), startCell.getMonth(), startCell.getDate() + i);
      cells.push({
        day: d.getDate(),
        ms: new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime(),
        inMonth: d.getMonth() === viewMonth,
      });
    }
    return cells;
  });

  function shiftMonth(delta: number) {
    const d = new Date(viewYear, viewMonth + delta, 1);
    viewYear = d.getFullYear();
    viewMonth = d.getMonth();
  }

  function applyQuickPreset(preset: 'month' | 'last_month' | 'week' | 'all') {
    const now = new Date();
    if (preset === 'all') {
      void budgetStore.setDateRange(null, null, 'all');
      return;
    }
    if (preset === 'month') {
      const s = Math.floor(new Date(now.getFullYear(), now.getMonth(), 1, 0, 0, 0).getTime() / 1000);
      const e = Math.floor(
        new Date(now.getFullYear(), now.getMonth() + 1, 0, 23, 59, 59).getTime() / 1000,
      );
      void budgetStore.setDateRange(s, e, 'month');
      return;
    }
    if (preset === 'last_month') {
      const s = Math.floor(
        new Date(now.getFullYear(), now.getMonth() - 1, 1, 0, 0, 0).getTime() / 1000,
      );
      const e = Math.floor(
        new Date(now.getFullYear(), now.getMonth(), 0, 23, 59, 59).getTime() / 1000,
      );
      void budgetStore.setDateRange(s, e, 'last_month');
      return;
    }
    const dow = (now.getDay() + 6) % 7;
    const mon = new Date(now.getFullYear(), now.getMonth(), now.getDate() - dow, 0, 0, 0);
    const sun = new Date(mon.getFullYear(), mon.getMonth(), mon.getDate() + 6, 23, 59, 59);
    void budgetStore.setDateRange(
      Math.floor(mon.getTime() / 1000),
      Math.floor(sun.getTime() / 1000),
      'week',
    );
  }

  function startCellPointer(ms: number) {
    dragging = true;
    dragAnchorMs = ms;
    selStartMs = ms;
    selEndMs = ms;
  }

  function enterCellPointer(ms: number) {
    if (!dragging || dragAnchorMs === null) return;
    selStartMs = Math.min(dragAnchorMs, ms);
    selEndMs = Math.max(dragAnchorMs, ms);
  }

  function finishCellPointer() {
    if (!dragging) return;
    dragging = false;
    dragAnchorMs = null;
  }

  function applyCustomSelection() {
    if (selStartMs === null) return;
    const s = Math.floor(selStartMs / 1000);
    const endDay = new Date(selEndMs ?? selStartMs);
    const e = Math.floor(
      new Date(endDay.getFullYear(), endDay.getMonth(), endDay.getDate(), 23, 59, 59).getTime() /
        1000,
    );
    void budgetStore.setDateRange(s, e, 'custom');
  }

  const todayMs = $derived.by(() => {
    const n = new Date();
    return new Date(n.getFullYear(), n.getMonth(), n.getDate()).getTime();
  });
</script>

<svelte:window onpointerup={finishCellPointer} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="fixed inset-0 z-[70] bg-black/75 flex items-end sm:items-center justify-center p-0 sm:p-4"
  onclick={() => (budgetStore.dateRangeModalOpen = false)}
>
  <div
    class="w-full max-w-sm rounded-t-[20px] sm:rounded-[18px] bg-[#121214] border border-[var(--border-default)] p-4 flex flex-col gap-3.5 shadow-2xl"
    onclick={(e) => e.stopPropagation()}
  >
    <div class="flex items-center justify-between">
      <h3 class="font-headline text-[15px] font-semibold text-[var(--text-primary)]">
        {i18n.t('budget.date_label')}
      </h3>
      <button
        type="button"
        onclick={() => (budgetStore.dateRangeModalOpen = false)}
        class="h-7 w-7 rounded-full hover:bg-white/10 flex items-center justify-center text-[var(--text-secondary)]"
      >
        <UI_ICONS.X size={16} />
      </button>
    </div>

    <!-- Quick Presets -->
    <div class="grid grid-cols-2 gap-1.5 text-xs">
      <button
        type="button"
        onclick={() => applyQuickPreset('month')}
        class="rounded-[10px] px-3 py-2 text-left border transition-colors {budgetStore.rangePreset === 'month'
          ? 'border-[var(--accent)] bg-[var(--accent-tint)] text-[var(--accent)] font-medium'
          : 'border-white/10 bg-[#18181B] text-[var(--text-primary)] hover:border-white/25'}"
      >
        {i18n.t('budget.this_month')}
      </button>
      <button
        type="button"
        onclick={() => applyQuickPreset('last_month')}
        class="rounded-[10px] px-3 py-2 text-left border transition-colors {budgetStore.rangePreset === 'last_month'
          ? 'border-[var(--accent)] bg-[var(--accent-tint)] text-[var(--accent)] font-medium'
          : 'border-white/10 bg-[#18181B] text-[var(--text-primary)] hover:border-white/25'}"
      >
        {i18n.t('budget.last_month')}
      </button>
      <button
        type="button"
        onclick={() => applyQuickPreset('week')}
        class="rounded-[10px] px-3 py-2 text-left border transition-colors {budgetStore.rangePreset === 'week'
          ? 'border-[var(--accent)] bg-[var(--accent-tint)] text-[var(--accent)] font-medium'
          : 'border-white/10 bg-[#18181B] text-[var(--text-primary)] hover:border-white/25'}"
      >
        {i18n.t('budget.this_week')}
      </button>
      <button
        type="button"
        onclick={() => applyQuickPreset('all')}
        class="rounded-[10px] px-3 py-2 text-left border transition-colors {budgetStore.rangePreset === 'all'
          ? 'border-[var(--accent)] bg-[var(--accent-tint)] text-[var(--accent)] font-medium'
          : 'border-white/10 bg-[#18181B] text-[var(--text-primary)] hover:border-white/25'}"
      >
        {i18n.t('budget.all_time')}
      </button>
    </div>

    <!-- Month Navigation -->
    <div class="flex items-center justify-between pt-1">
      <button
        type="button"
        onclick={() => shiftMonth(-1)}
        class="h-7 w-7 rounded-full hover:bg-white/10 flex items-center justify-center text-[var(--text-secondary)]"
      >
        <UI_ICONS.ChevronLeft size={16} />
      </button>
      <span class="text-[13px] font-semibold capitalize text-[var(--text-primary)]">{monthTitle}</span>
      <button
        type="button"
        onclick={() => shiftMonth(1)}
        class="h-7 w-7 rounded-full hover:bg-white/10 flex items-center justify-center text-[var(--text-secondary)]"
      >
        <UI_ICONS.ChevronRight size={16} />
      </button>
    </div>

    <!-- Weekday Headers -->
    <div class="grid grid-cols-7 text-center text-[10.5px] text-[#6E6E73] font-medium">
      {#each weekDays as wd}
        <span>{wd}</span>
      {/each}
    </div>

    <!-- Interactive Drag-Range Calendar -->
    <div class="grid grid-cols-7 gap-y-1 select-none">
      {#each calendarCells as cell (cell.ms)}
        {@const inRange =
          selStartMs !== null &&
          selEndMs !== null &&
          cell.ms >= selStartMs &&
          cell.ms <= selEndMs}
        {@const isEdge = cell.ms === selStartMs || cell.ms === selEndMs}
        {@const isToday = cell.ms === todayMs}
        <button
          type="button"
          onpointerdown={() => startCellPointer(cell.ms)}
          onpointerenter={() => enterCellPointer(cell.ms)}
          class="h-8 text-xs font-mono-num flex items-center justify-center transition-colors {isEdge
            ? 'rounded-full bg-[var(--accent)] text-[var(--on-accent)] font-semibold'
            : inRange
              ? 'bg-[var(--accent)]/20 text-[var(--text-primary)]'
              : isToday
                ? 'rounded-full border border-[var(--accent)]/60 text-[var(--accent)]'
                : cell.inMonth
                  ? 'rounded-full text-[var(--text-primary)] hover:bg-white/10'
                  : 'rounded-full text-[#48484A] hover:bg-white/5'}"
        >
          {cell.day}
        </button>
      {/each}
    </div>

    <div class="flex items-center justify-end gap-2 pt-1">
      <button
        type="button"
        onclick={() => (budgetStore.dateRangeModalOpen = false)}
        class="rounded-[10px] px-3.5 py-1.5 text-xs text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
      >
        {i18n.t('common.cancel')}
      </button>
      <button
        type="button"
        disabled={selStartMs === null}
        onclick={applyCustomSelection}
        class="rounded-[10px] bg-[var(--accent)] text-[var(--on-accent)] px-4 py-1.5 text-xs font-semibold disabled:opacity-40"
      >
        {i18n.t('common.done')}
      </button>
    </div>
  </div>
</div>
