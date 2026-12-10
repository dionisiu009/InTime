<script lang="ts">
  import { schedulerStore } from '$lib/application/schedulerStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';

  const activeTasks = $derived(
    workspaceStore.allObjects.filter((o) => o.type === 'task' && o.task && o.task.status !== 'done'),
  );

  const progressFraction = $derived(
    schedulerStore.plannedMinutes > 0
      ? 1 - schedulerStore.remainingSeconds / (schedulerStore.plannedMinutes * 60)
      : 0,
  );
  const circumference = 2 * Math.PI * 84;
  const dashOffset = $derived(circumference * (1 - Math.min(1, Math.max(0, progressFraction))));

  const timeDisplay = $derived.by(() => {
    const mins = Math.floor(schedulerStore.remainingSeconds / 60);
    const secs = schedulerStore.remainingSeconds % 60;
    return `${String(mins).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
  });

  function onSelectTask(e: Event) {
    const id = (e.currentTarget as HTMLSelectElement).value || null;
    const found = activeTasks.find((t) => t.id === id);
    schedulerStore.selectTask(id, found?.task?.durationMin ?? 25);
  }
</script>

<div class="max-w-lg mx-auto py-4 flex flex-col items-center gap-6">
  <h2 class="font-headline text-lg font-semibold text-center">{i18n.t('focus.title')}</h2>

  <select
    value={schedulerStore.activeTaskId ?? ''}
    onchange={onSelectTask}
    class="w-full rounded-[12px] bg-[var(--surface-card)] border border-[var(--border-default)] px-3.5 py-2.5 text-sm text-[var(--text-primary)]"
  >
    <option value="">{i18n.t('focus.select_task')}</option>
    {#each activeTasks as t (t.id)}
      <option value={t.id}>{t.title} ({t.task?.durationMin ?? 25}m)</option>
    {/each}
  </select>

  <!-- Circular AMOLED Timer -->
  <div class="relative h-52 w-52 flex items-center justify-center">
    <svg viewBox="0 0 200 200" class="h-full w-full -rotate-90">
      <circle cx="100" cy="100" r="84" fill="none" stroke="#1C1C1C" stroke-width="8" />
      <circle
        cx="100"
        cy="100"
        r="84"
        fill="none"
        stroke="var(--accent)"
        stroke-width="8"
        stroke-linecap="round"
        stroke-dasharray={circumference}
        stroke-dashoffset={dashOffset}
        class="transition-all duration-500"
      />
    </svg>
    <div class="absolute flex flex-col items-center">
      <span class="font-mono-num text-4xl font-semibold tracking-tight">{timeDisplay}</span>
      <span class="text-xs text-[var(--text-secondary)] mt-1">
        {i18n.t('focus.interruptions')}: {schedulerStore.interruptions}
      </span>
    </div>
  </div>

  <!-- Controls -->
  <div class="flex flex-wrap items-center justify-center gap-2">
    {#if schedulerStore.isRunning}
      <button
        type="button"
        onclick={() => schedulerStore.pauseTimer()}
        class="inline-flex items-center gap-2 rounded-full bg-[var(--surface-card)] border border-[var(--accent)] text-[var(--accent)] px-6 py-2.5 text-sm font-semibold"
      >
        <UI_ICONS.Pause size={16} />
        <span>{i18n.t('focus.pause')}</span>
      </button>
    {:else}
      <button
        type="button"
        onclick={() => schedulerStore.startTimer()}
        class="inline-flex items-center gap-2 rounded-full bg-[var(--accent)] text-[var(--on-accent)] px-6 py-2.5 text-sm font-semibold"
      >
        <UI_ICONS.Play size={16} />
        <span>{i18n.t('focus.start')}</span>
      </button>
    {/if}

    <button
      type="button"
      onclick={() => schedulerStore.addInterruption()}
      class="rounded-full bg-[var(--surface-card)] border border-[var(--border-default)] px-4 py-2.5 text-xs font-medium text-[var(--text-primary)]"
    >
      {i18n.t('focus.add_interruption')}
    </button>

    <button
      type="button"
      onclick={() => schedulerStore.finishSession()}
      class="rounded-full bg-[var(--cat-green-tint)] border border-[#6BD968]/40 text-[#6BD968] px-4 py-2.5 text-xs font-semibold"
    >
      {i18n.t('focus.finish_session')}
    </button>
  </div>

  {#if schedulerStore.activeTaskId}
    <button
      type="button"
      onclick={async () => {
        await schedulerStore.replanDrift(15);
        await workspaceStore.navigateTo({ kind: 'tool', toolId: 'tasks' });
      }}
      class="w-full rounded-[12px] bg-[var(--surface-card)] border border-[var(--border-default)] py-2.5 text-xs font-medium text-[var(--accent)] hover:border-[var(--accent)]"
    >
      {i18n.t('focus.drift_replan')}
    </button>
  {/if}

  <!-- K_err Stats -->
  <div class="w-full grid grid-cols-2 gap-3">
    <div class="rounded-[14px] bg-[var(--surface-card)] border border-[var(--border-default)] p-3.5 text-center">
      <div class="text-[11px] text-[var(--text-secondary)]">{i18n.t('focus.k_err')}</div>
      <div class="font-mono-num text-xl font-semibold text-[var(--accent)] mt-1">
        {schedulerStore.stats.globalKErr.toFixed(2)}×
      </div>
    </div>
    <div class="rounded-[14px] bg-[var(--surface-card)] border border-[var(--border-default)] p-3.5 text-center">
      <div class="text-[11px] text-[var(--text-secondary)]">{i18n.t('focus.sessions_count')}</div>
      <div class="font-mono-num text-xl font-semibold text-[var(--text-primary)] mt-1">
        {schedulerStore.stats.totalSessions}
      </div>
    </div>
  </div>
</div>
