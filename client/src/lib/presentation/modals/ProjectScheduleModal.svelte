<script lang="ts">
  import { untrack } from 'svelte';
  import type { ProjectSchedule, WeekSchedule } from '$lib/domain/types';
  import { hhMmToMin, minToHhMm, todayYmd } from '$lib/domain/projectSchedule';
  import { appStore } from '$lib/application/appStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { ipc } from '$lib/infrastructure/ipc';
  import { UI_ICONS } from '$lib/infrastructure/icons';

  interface Props {
    projectId: string;
    onClose: () => void;
  }

  let { projectId, onClose }: Props = $props();

  const project = $derived(workspaceStore.projects.find((p) => p.id === projectId) ?? null);

  const initialSched = untrack(() => project?.schedule ?? null);

  let mode = $state<'weekly' | 'cycle'>(initialSched?.mode ?? 'weekly');
  let startDate = $state(
    initialSched?.mode === 'weekly' ? initialSched.startDate : todayYmd(),
  );
  let weeks = $state<WeekSchedule[]>(
    initialSched?.mode === 'weekly' && initialSched.weeks.length > 0
      ? initialSched.weeks.map((w) => ({
          days: [...w.days],
          startMin: w.startMin,
          endMin: w.endMin,
        }))
      : [{ days: [1, 2, 3, 4, 5], startMin: 9 * 60, endMin: 17 * 60 }],
  );

  let workDays = $state(initialSched?.mode === 'cycle' ? initialSched.workDays : 5);
  let offDays = $state(initialSched?.mode === 'cycle' ? initialSched.offDays : 2);
  let anchorDate = $state(
    initialSched?.mode === 'cycle' ? initialSched.anchorDate : todayYmd(),
  );
  let cycleStartMin = $state(initialSched?.mode === 'cycle' ? initialSched.startMin : 9 * 60);
  let cycleEndMin = $state(initialSched?.mode === 'cycle' ? initialSched.endMin : 17 * 60);
  let saving = $state(false);

  const WEEKDAYS = [
    { iso: 1, key: 'project_schedule.day_mon' },
    { iso: 2, key: 'project_schedule.day_tue' },
    { iso: 3, key: 'project_schedule.day_wed' },
    { iso: 4, key: 'project_schedule.day_thu' },
    { iso: 5, key: 'project_schedule.day_fri' },
    { iso: 6, key: 'project_schedule.day_sat' },
    { iso: 7, key: 'project_schedule.day_sun' },
  ] as const;

  const CYCLE_PRESETS = [
    { work: 5, off: 2, label: '5/2' },
    { work: 3, off: 2, label: '3/2' },
    { work: 2, off: 2, label: '2/2' },
  ] as const;

  function toggleDay(weekIdx: number, iso: number) {
    weeks = weeks.map((w, idx) => {
      if (idx !== weekIdx) return w;
      const has = w.days.includes(iso);
      const nextDays = has
        ? w.days.filter((d) => d !== iso)
        : [...w.days, iso].sort((a, b) => a - b);
      return { ...w, days: nextDays };
    });
  }

  function setWeekTime(weekIdx: number, field: 'startMin' | 'endMin', val: string) {
    const min = hhMmToMin(val, field === 'startMin' ? 540 : 1020);
    weeks = weeks.map((w, idx) => {
      if (idx !== weekIdx) return w;
      const next = { ...w, [field]: min };
      if (next.endMin <= next.startMin) {
        if (field === 'startMin') next.endMin = Math.min(1440, next.startMin + 60);
        else next.startMin = Math.max(0, next.endMin - 60);
      }
      return next;
    });
  }

  function addWeek() {
    const prev = weeks[weeks.length - 1];
    weeks = [
      ...weeks,
      {
        days: prev ? [...prev.days] : [1, 2, 3, 4, 5],
        startMin: prev?.startMin ?? 9 * 60,
        endMin: prev?.endMin ?? 17 * 60,
      },
    ];
  }

  function removeWeek(idx: number) {
    if (weeks.length <= 1) return;
    weeks = weeks.filter((_, i) => i !== idx);
  }

  async function saveSchedule() {
    if (saving || !project) return;
    saving = true;
    try {
      const payload: ProjectSchedule =
        mode === 'weekly'
          ? {
              mode: 'weekly',
              startDate: startDate || todayYmd(),
              weeks: weeks.map((w) => ({
                days: w.days,
                startMin: w.startMin,
                endMin: Math.max(w.startMin + 5, w.endMin),
              })),
            }
          : {
              mode: 'cycle',
              workDays: Math.min(31, Math.max(1, Math.round(workDays) || 1)),
              offDays: Math.min(31, Math.max(0, Math.round(offDays) || 0)),
              anchorDate: anchorDate || todayYmd(),
              startMin: cycleStartMin,
              endMin: Math.max(cycleStartMin + 5, cycleEndMin),
            };
      await ipc.updateProject({ id: project.id, schedule: payload });
      await workspaceStore.refreshMeta();
      onClose();
    } catch (err) {
      appStore.showError(err);
    } finally {
      saving = false;
    }
  }

  async function clearSchedule() {
    if (saving || !project) return;
    saving = true;
    try {
      await ipc.updateProject({ id: project.id, schedule: null });
      await workspaceStore.refreshMeta();
      onClose();
    } catch (err) {
      appStore.showError(err);
    } finally {
      saving = false;
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="fixed inset-0 z-[75] bg-black/75 flex items-center justify-center p-3 sm:p-4" onclick={onClose}>
  <div
    class="w-full max-w-[420px] max-h-[90vh] overflow-y-auto rounded-[22px] bg-[#121212] border border-[var(--border-default)] p-4 animate-modal-pop shadow-2xl flex flex-col gap-3.5"
    onclick={(e) => e.stopPropagation()}
  >
    <!-- Header -->
    <div class="flex items-center justify-between gap-2">
      <div class="flex items-center gap-2 text-[14.5px] font-medium text-[var(--text-primary)] min-w-0">
        <UI_ICONS.Calendar size={16} class="text-[var(--accent)] shrink-0" />
        <span class="truncate">{i18n.t('project_schedule.title')}</span>
      </div>
      <button
        type="button"
        onclick={onClose}
        aria-label={i18n.t('common.close')}
        class="h-7 w-7 rounded-full text-[var(--text-secondary)] hover:text-white hover:bg-[var(--surface-popover)] inline-flex items-center justify-center shrink-0"
      >
        <UI_ICONS.X size={16} />
      </button>
    </div>

    <!-- Mode Switcher: Weekly | Cycle (X/Y) -->
    <div class="grid grid-cols-2 gap-1 rounded-[12px] bg-[#1B1B1B] p-1 border border-[var(--border-default)]">
      <button
        type="button"
        onclick={() => (mode = 'weekly')}
        class="py-1.5 px-2 rounded-[9px] text-[12.5px] font-medium transition-colors truncate {mode === 'weekly'
          ? 'bg-[#282828] text-[var(--accent)]'
          : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
      >
        {i18n.t('project_schedule.mode_weekly')}
      </button>
      <button
        type="button"
        onclick={() => (mode = 'cycle')}
        class="py-1.5 px-2 rounded-[9px] text-[12.5px] font-medium transition-colors truncate {mode === 'cycle'
          ? 'bg-[#282828] text-[var(--accent)]'
          : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
      >
        {i18n.t('project_schedule.mode_cycle')}
      </button>
    </div>

    {#if mode === 'weekly'}
      <label class="flex items-center justify-between gap-2 rounded-[14px] bg-[#181818] border border-[var(--border-default)] px-3.5 py-2.5 text-[13px]">
        <span class="text-[#8E8E93]">{i18n.t('project_schedule.start_date')}</span>
        <input
          type="date"
          bind:value={startDate}
          class="bg-transparent font-mono-num text-[13px] text-[var(--text-primary)]"
        />
      </label>

      <div class="flex flex-col gap-2.5">
        {#each weeks as week, wIdx (wIdx)}
          <div class="rounded-[16px] bg-[#181818] border border-[var(--border-default)] p-3 flex flex-col gap-2.5">
            <div class="flex items-center justify-between">
              <span class="text-[12.5px] font-medium text-[var(--text-primary)]">
                {i18n.t('project_schedule.week_label', { num: wIdx + 1 })}
              </span>
              {#if weeks.length > 1}
                <button
                  type="button"
                  onclick={() => removeWeek(wIdx)}
                  class="text-[11.5px] text-[#8E8E93] hover:text-[var(--status-error-text)] transition-colors"
                >
                  {i18n.t('common.delete')}
                </button>
              {/if}
            </div>

            <!-- Days row -->
            <div class="grid grid-cols-7 gap-1">
              {#each WEEKDAYS as day (day.iso)}
                {@const active = week.days.includes(day.iso)}
                <button
                  type="button"
                  onclick={() => toggleDay(wIdx, day.iso)}
                  class="py-1.5 rounded-[8px] text-[11.5px] font-medium transition-colors border {active
                    ? 'bg-[var(--accent-tint)] border-[var(--accent)] text-[var(--accent)]'
                    : 'bg-[#121212] border-[var(--border-default)] text-[#8E8E93] hover:text-white'}"
                >
                  {i18n.t(day.key)}
                </button>
              {/each}
            </div>

            <!-- Time range -->
            <div class="grid grid-cols-2 gap-2 pt-0.5">
              <label class="flex items-center justify-between gap-1 rounded-[10px] bg-[#121212] border border-[var(--border-default)] px-2.5 py-1.5 text-[12px]">
                <span class="text-[#8E8E93]">{i18n.t('date_sheet.start')}</span>
                <input
                  type="time"
                  value={minToHhMm(week.startMin)}
                  onchange={(e) => setWeekTime(wIdx, 'startMin', e.currentTarget.value)}
                  class="bg-transparent font-mono-num text-[12px] text-[var(--text-primary)]"
                />
              </label>
              <label class="flex items-center justify-between gap-1 rounded-[10px] bg-[#121212] border border-[var(--border-default)] px-2.5 py-1.5 text-[12px]">
                <span class="text-[#8E8E93]">{i18n.t('date_sheet.end')}</span>
                <input
                  type="time"
                  value={minToHhMm(week.endMin)}
                  onchange={(e) => setWeekTime(wIdx, 'endMin', e.currentTarget.value)}
                  class="bg-transparent font-mono-num text-[12px] text-[var(--text-primary)]"
                />
              </label>
            </div>
          </div>
        {/each}
      </div>

      <button
        type="button"
        onclick={addWeek}
        class="w-full py-2 rounded-[12px] border border-dashed border-[var(--border-default)] text-[12.5px] font-medium text-[var(--accent)] hover:border-[var(--accent)] hover:bg-[var(--accent-tint)]/40 transition-colors"
      >
        {i18n.t('project_schedule.add_week')}
      </button>

      <p class="text-[11.5px] text-[#8E8E93] leading-snug px-0.5">
        {i18n.t('project_schedule.weekly_hint')}
      </p>
    {:else}
      <!-- Cycle presets -->
      <div class="grid grid-cols-3 gap-1.5">
        {#each CYCLE_PRESETS as preset (preset.label)}
          {@const isSelected = workDays === preset.work && offDays === preset.off}
          <button
            type="button"
            onclick={() => {
              workDays = preset.work;
              offDays = preset.off;
            }}
            class="py-1.5 rounded-[10px] font-mono-num text-[12.5px] font-medium border transition-colors {isSelected
              ? 'bg-[var(--accent-tint)] border-[var(--accent)] text-[var(--accent)]'
              : 'bg-[#181818] border-[var(--border-default)] text-[#8E8E93] hover:text-white'}"
          >
            {preset.label}
          </button>
        {/each}
      </div>

      <!-- Custom X / Y inputs -->
      <div class="grid grid-cols-2 gap-2">
        <label class="flex flex-col gap-1 rounded-[14px] bg-[#181818] border border-[var(--border-default)] px-3 py-2 text-[12px]">
          <span class="text-[#8E8E93]">{i18n.t('project_schedule.work_days')}</span>
          <input
            type="number"
            min="1"
            max="31"
            bind:value={workDays}
            class="bg-transparent font-mono-num text-[15px] font-semibold text-[var(--accent)]"
          />
        </label>
        <label class="flex flex-col gap-1 rounded-[14px] bg-[#181818] border border-[var(--border-default)] px-3 py-2 text-[12px]">
          <span class="text-[#8E8E93]">{i18n.t('project_schedule.off_days')}</span>
          <input
            type="number"
            min="0"
            max="31"
            bind:value={offDays}
            class="bg-transparent font-mono-num text-[15px] font-semibold text-[var(--text-primary)]"
          />
        </label>
      </div>

      <label class="flex items-center justify-between gap-2 rounded-[14px] bg-[#181818] border border-[var(--border-default)] px-3.5 py-2.5 text-[13px]">
        <span class="text-[#8E8E93]">{i18n.t('project_schedule.anchor_date')}</span>
        <input
          type="date"
          bind:value={anchorDate}
          class="bg-transparent font-mono-num text-[13px] text-[var(--text-primary)]"
        />
      </label>

      <div class="grid grid-cols-2 gap-2">
        <label class="flex items-center justify-between gap-1 rounded-[14px] bg-[#181818] border border-[var(--border-default)] px-3 py-2 text-[12.5px]">
          <span class="text-[#8E8E93]">{i18n.t('date_sheet.start')}</span>
          <input
            type="time"
            value={minToHhMm(cycleStartMin)}
            onchange={(e) => {
              cycleStartMin = hhMmToMin(e.currentTarget.value, 540);
              if (cycleEndMin <= cycleStartMin) cycleEndMin = Math.min(1440, cycleStartMin + 60);
            }}
            class="bg-transparent font-mono-num text-[12.5px] text-[var(--text-primary)]"
          />
        </label>
        <label class="flex items-center justify-between gap-1 rounded-[14px] bg-[#181818] border border-[var(--border-default)] px-3 py-2 text-[12.5px]">
          <span class="text-[#8E8E93]">{i18n.t('date_sheet.end')}</span>
          <input
            type="time"
            value={minToHhMm(cycleEndMin)}
            onchange={(e) => {
              cycleEndMin = hhMmToMin(e.currentTarget.value, 1020);
              if (cycleEndMin <= cycleStartMin) cycleStartMin = Math.max(0, cycleEndMin - 60);
            }}
            class="bg-transparent font-mono-num text-[12.5px] text-[var(--text-primary)]"
          />
        </label>
      </div>
    {/if}

    <!-- Bottom Action Bar -->
    <div class="flex items-center justify-between gap-2 pt-1">
      <button
        type="button"
        disabled={saving}
        onclick={clearSchedule}
        class="px-3 py-2 rounded-[10px] text-[12.5px] text-[var(--status-error-text)] hover:bg-[var(--status-error-tint)] transition-colors"
      >
        {i18n.t('project_schedule.clear')}
      </button>
      <div class="flex items-center gap-2">
        <button
          type="button"
          onclick={onClose}
          class="px-3.5 py-2 rounded-[10px] text-[13px] text-[var(--text-secondary)] hover:text-white hover:bg-[var(--surface-popover)]"
        >
          {i18n.t('common.cancel')}
        </button>
        <button
          type="button"
          disabled={saving}
          onclick={saveSchedule}
          class="px-5 py-2 rounded-[10px] text-[13px] font-semibold bg-[var(--accent)] text-[var(--on-accent)] hover:brightness-110 disabled:opacity-50"
        >
          {i18n.t('common.done')}
        </button>
      </div>
    </div>
  </div>
</div>
