<script lang="ts">
  import type { CardViewMode, ObjectCardDto } from '$lib/domain/types';
  import { appStore } from '$lib/application/appStore.svelte';
  import { budgetStore } from '$lib/application/budgetStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { formatScheduledRange, formatZoneDate, getPriorityTitleClass } from '$lib/domain/dateColors';
  import { extractPlainText } from '$lib/domain/wikiLinks';
  import { i18n } from '$lib/i18n/index.svelte';
  import { getDefaultTypeColor, UI_ICONS } from '$lib/infrastructure/icons';
  import { setCompactDragImage } from '$lib/infrastructure/dragGhost';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';
  import EnergyIcon from '$lib/presentation/common/EnergyIcon.svelte';
  import TomatoIcon from '$lib/presentation/common/TomatoIcon.svelte';

  interface Props {
    object: ObjectCardDto;
    viewMode?: CardViewMode;
    showDetails?: boolean;
    onOpen?: (obj: ObjectCardDto) => void;
  }

  let {
    object,
    viewMode = 'medium',
    showDetails = true,
    onOpen,
  }: Props = $props();

  let snakeActive = $state(false);
  let showConfetti = $state(false);
  let voicePlaying = $state(false);
  let secretRevealed = $state(false);

  let holdStartTimer: ReturnType<typeof setTimeout> | null = null;
  let holdSelectTimer: ReturnType<typeof setTimeout> | null = null;
  let longPressTriggered = false;

  const isSelected = $derived(workspaceStore.selectedSet.has(object.id));
  const isCompleted = $derived(
    object.type === 'task' && object.task
      ? object.task.status === 'done'
      : Boolean(object.metadata?.completed),
  );
  const titleColorClass = $derived(getPriorityTitleClass(object.priority));
  const objectColor = $derived(object.accentColor ?? null);
  const progressColor = $derived(objectColor ?? 'var(--accent)');
  const weekLabels = $derived(i18n.weekDayLabels());

  const alarmCount = $derived(object.reminders.filter((r) => r.kind === 'alarm').length);
  const bellCount = $derived(object.reminders.filter((r) => r.kind === 'bell').length);

  const primaryDateTs = $derived(
    object.task?.deadlineTs ??
      object.transaction?.txDate ??
      (typeof object.metadata?.birthdayTs === 'number' ? object.metadata.birthdayTs : null) ??
      (typeof object.metadata?.eventDateTs === 'number' ? object.metadata.eventDateTs : null) ??
      object.secret?.rotationDate ??
      null,
  );
  const dateDisplay = $derived.by(() => {
    if (object.type === 'task' && object.task?.scheduledStartTs && !object.task.isAllDay) {
      return formatScheduledRange(
        object.task.scheduledStartTs,
        object.task.scheduledEndTs,
        false,
      );
    }
    return formatZoneDate(primaryDateTs, object.type === 'task' || object.type === 'meeting');
  });

  const borderClass = $derived.by(() => {
    if (object.fileMissing && isSelected) return 'border-broken-selected border-transparent';
    if (object.fileMissing) return 'border-[1.5px] border-[var(--status-error)]';
    if (isSelected) return 'border-[1.5px] border-[var(--accent)]';
    if (object.isCutInBuffer) return 'border-[1.5px] border-dashed border-[var(--border-cut)]';
    return 'border border-[var(--border-default)]';
  });

  function clearHoldTimers() {
    if (holdStartTimer) clearTimeout(holdStartTimer);
    if (holdSelectTimer) clearTimeout(holdSelectTimer);
    holdStartTimer = null;
    holdSelectTimer = null;
    snakeActive = false;
  }

  function handlePointerDown(e: PointerEvent) {
    if (e.button !== 0) return;
    longPressTriggered = false;
    holdStartTimer = setTimeout(() => {
      snakeActive = true;
    }, 150);
    holdSelectTimer = setTimeout(() => {
      longPressTriggered = true;
      snakeActive = false;
      workspaceStore.toggleSelect(object.id);
    }, 480);
  }

  function handleCardClick() {
    if (longPressTriggered) {
      longPressTriggered = false;
      return;
    }
    if (workspaceStore.isSelectionMode) {
      workspaceStore.toggleSelect(object.id);
      return;
    }
    if (onOpen) {
      onOpen(object);
    } else {
      workspaceStore.openObjectEditor(object.id);
    }
  }

  async function toggleObjectDone(e: MouseEvent) {
    e.stopPropagation();
    if (object.type === 'task' && object.task) {
      const next = object.task.status === 'done' ? 'todo' : 'done';
      if (next === 'done') {
        showConfetti = true;
        setTimeout(() => (showConfetti = false), 700);
      }
      await workspaceStore.setTaskStatus(object.id, next);
      return;
    }
    if (object.type === 'transaction' && object.transaction) {
      await budgetStore.toggleTransactionConfirmed(object.id, !object.transaction.confirmed);
      return;
    }
    const nextDone = !Boolean(object.metadata?.completed);
    if (nextDone) {
      showConfetti = true;
      setTimeout(() => (showConfetti = false), 700);
    }
    await workspaceStore.updateObject({
      id: object.id,
      metadata: { ...(object.metadata ?? {}), completed: nextDone },
    });
  }

  async function toggleHabit(e: MouseEvent, idx: number) {
    e.stopPropagation();
    await workspaceStore.toggleHabitDay(object.id, idx);
  }

  function handleDragStart(e: DragEvent) {
    const ids = isSelected ? workspaceStore.selectedIds : [object.id];
    e.dataTransfer?.setData('application/x-intime-objects', JSON.stringify(ids));
    e.dataTransfer?.setData(
      'application/x-intime-pin',
      JSON.stringify({ entityType: 'object', entityId: object.id }),
    );
    const label = ids.length > 1
      ? `${ids.length}×`
      : object.title || i18n.t(`type.${object.type}`);
    setCompactDragImage(e, label, objectColor ?? getDefaultTypeColor(object.type));
  }

  function strMeta(key: string, fallback = ''): string {
    const v = object.metadata?.[key];
    return typeof v === 'string' ? v : fallback;
  }

  function numMeta(key: string): number | null {
    const v = object.metadata?.[key];
    return typeof v === 'number' ? v : null;
  }

  function arrMeta(key: string): string[] {
    const v = object.metadata?.[key];
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : [];
  }
</script>

<!-- Shared completion checkbox across all object types -->
{#snippet completionCheckbox(marginTop = false)}
  <button
    type="button"
    onclick={toggleObjectDone}
    aria-label="Toggle completed"
    class="relative {marginTop ? 'mt-0.5' : ''} h-4 w-4 rounded-[4px] border-[1.5px] flex items-center justify-center shrink-0 transition-colors"
    style="border-color: {objectColor ?? '#8E8E93'}; background-color: {isCompleted
      ? objectColor ?? 'var(--accent)'
      : 'transparent'};"
  >
    {#if isCompleted}
      <UI_ICONS.Check size={11} class="text-black" strokeWidth={3} />
    {/if}
    {#if showConfetti}
      <span class="absolute inset-0 pointer-events-none">
        {#each [0, 1, 2, 3, 4, 5] as p}
          <span
            class="confetti-particle absolute left-1/2 top-1/2 h-1.5 w-1.5 rounded-full"
            style="--tx: {Math.cos((p * 60 * Math.PI) / 180) * 24}px; --ty: {Math.sin((p * 60 * Math.PI) / 180) * 24}px; background: {['#FF7A00', '#6BD968', '#4B8BFF', '#F5B731', '#A78BFA', '#EF4444'][p]};"
          ></span>
        {/each}
      </span>
    {/if}
  </button>
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  draggable="true"
  ondragstart={handleDragStart}
  onpointerdown={handlePointerDown}
  onpointerup={clearHoldTimers}
  onpointerleave={clearHoldTimers}
  onpointercancel={clearHoldTimers}
  onclick={handleCardClick}
  onkeydown={(e) => e.key === 'Enter' && handleCardClick()}
  tabindex="0"
  role="button"
  class="relative rounded-[14px] bg-[var(--surface-card)] hover:bg-[var(--surface-card-hover)] transition-colors cursor-pointer select-none overflow-hidden {borderClass} {viewMode === 'compact'
    ? 'px-3 py-2'
    : 'p-3'}"
  style={isCompleted
    ? 'background-image: repeating-linear-gradient(-45deg, rgba(90, 90, 96, 0.45) 0px, rgba(90, 90, 96, 0.45) 1.5px, transparent 1.5px, transparent 8.5px);'
    : undefined}
>
  <!-- Long-Press SVG Snake Border -->
  {#if snakeActive}
    <svg class="absolute inset-0 w-full h-full pointer-events-none z-10" preserveAspectRatio="none">
      <rect
        x="1"
        y="1"
        width="calc(100% - 2px)"
        height="calc(100% - 2px)"
        rx="13"
        fill="none"
        stroke="var(--accent)"
        stroke-width="2"
        pathLength="1000"
        class="snake-rect"
      />
    </svg>
  {/if}

  {#if viewMode === 'compact'}
    <!-- COMPACT (1 LINE) -->
    <div class="flex items-center justify-between gap-2 min-w-0">
      <div class="flex items-center gap-2 min-w-0 flex-1">
        {#if object.type === 'task' && object.task}
          {@render completionCheckbox(false)}
        {:else if object.type === 'transaction' && object.transaction}
          <button
            type="button"
            onclick={toggleObjectDone}
            aria-label="Toggle completed"
            class="h-4 w-4 rounded-[4px] border-[1.5px] flex items-center justify-center shrink-0"
            style="border-color: {object.transaction.direction === 'income' ? '#6BD968' : '#EF4444'};"
          >
            {#if object.transaction.confirmed || isCompleted}
              <UI_ICONS.Check size={11} class={object.transaction.direction === 'income' ? 'text-[#6BD968]' : 'text-[#EF4444]'} />
            {/if}
          </button>
        {:else if object.type === 'person'}
          {@render completionCheckbox(false)}
          <span
            class="h-5 w-5 rounded-full border-[1.5px] bg-[var(--surface-popover)] flex items-center justify-center text-[10px] font-semibold shrink-0"
            style="border-color: {objectColor ?? '#A78BFA'}; color: {objectColor ?? '#A78BFA'};"
          >
            {object.title.slice(0, 1)}
          </span>
        {:else if object.type === 'file'}
          {@render completionCheckbox(false)}
          <span class="h-5 w-5 rounded-[5px] bg-[var(--surface-popover)] flex items-center justify-center shrink-0">
            <AppIcon fallbackType="file" size={12} color={object.fileMissing ? '#EF4444' : objectColor ?? '#38BDF8'} />
          </span>
        {:else}
          {@render completionCheckbox(false)}
          <AppIcon
            name={object.customIcon}
            fallbackType={object.type}
            size={15}
            color={objectColor ?? getDefaultTypeColor(object.type)}
            class="shrink-0"
          />
        {/if}

        <span
          class="text-[14px] font-medium whitespace-normal break-words leading-snug {titleColorClass} {object.task?.status === 'done'
            ? 'line-through opacity-55'
            : isCompleted
              ? 'opacity-60'
              : ''}"
        >
          {object.title || i18n.t('task_editor.untitled')}
        </span>
      </div>

      <!-- Compact right indicator + conditional comment count -->
      <div class="flex items-center gap-2 shrink-0 text-[11.5px] font-mono-num">
        {#if object.fileMissing}
          <span class="text-[var(--status-error)] font-sans font-medium">{i18n.t('object.file_not_found')}</span>
        {:else if object.type === 'habit' && object.habit}
          <span class="text-[#FF7A00]">🔥 {object.habit.currentStreak}</span>
        {:else if object.type === 'book' && object.progressPct !== null}
          <span class="text-[var(--text-secondary)]">{Math.round(object.progressPct)}%</span>
        {:else if object.type === 'voice_note'}
          <span class="text-[var(--text-secondary)]">{strMeta('shortDuration', '01:00')}</span>
        {:else if object.type === 'secret'}
          <span class="text-[var(--text-secondary)]">······</span>
        {:else if object.type === 'person'}
          <span class="text-[var(--text-secondary)] font-sans">{strMeta('role')}</span>
        {:else if object.type === 'transaction' && object.transaction}
          <span class={object.transaction.direction === 'income' ? 'text-[#6BD968]' : 'text-[#EF4444]'}>
            {object.transaction.direction === 'income' ? '+' : '-'}{i18n.formatCurrency(object.transaction.amount, object.transaction.currency)}
          </span>
        {:else if dateDisplay.label}
          <span class={dateDisplay.colorClass}>{dateDisplay.label}</span>
        {/if}

        {#if object.commentsCount > 0}
          <span class="inline-flex items-center gap-1 rounded-full bg-[var(--surface-popover)] px-1.5 py-0.5 text-[11px] text-[var(--text-secondary)]">
            <UI_ICONS.MessageSquare size={10} />
            {object.commentsCount}
          </span>
        {/if}
      </div>
    </div>
  {:else}
    <!-- MEDIUM & LARGE MODES (Strict alignment: lines 2+ flush left under checkbox!) -->
    <div class="flex flex-col gap-1.5">
      <!-- File Wide Preview in Large Mode -->
      {#if viewMode === 'large' && object.type === 'file'}
        <div
          class="h-24 rounded-[10px] border border-[var(--border-default)] flex items-center justify-between px-4 {object.fileMissing
            ? 'bg-[var(--status-error-tint)]'
            : 'bg-gradient-to-br from-[#142238] via-[#181818] to-[#231830]'}"
        >
          <div class="flex items-center gap-2.5 min-w-0">
            <AppIcon fallbackType="file" size={26} color={object.fileMissing ? '#EF4444' : '#38BDF8'} />
            <div class="min-w-0">
              <div class="text-xs font-mono-num uppercase text-[var(--text-secondary)]">
                .{strMeta('ext', 'dat')} · {strMeta('sizeLabel', '1.2 MB')}
              </div>
              {#if object.fileMissing}
                <div class="text-xs font-medium text-[var(--status-error)]">
                  {i18n.t('object.file_not_found')}
                </div>
              {/if}
            </div>
          </div>
        </div>
      {/if}

      <div class="flex items-start gap-2.5">
        {#if viewMode === 'medium' && object.type === 'file'}
          <div
            class="h-14 w-14 rounded-[10px] border border-[var(--border-default)] flex items-center justify-center shrink-0 {object.fileMissing
              ? 'bg-[var(--status-error-tint)]'
              : 'bg-[#142238]'}"
          >
            <AppIcon fallbackType="file" size={20} color={object.fileMissing ? '#EF4444' : '#38BDF8'} />
          </div>
        {/if}

        <div class="flex-1 min-w-0 flex flex-col gap-1.5">
          <!-- Line 1: Leading control (checkbox / avatar / custom icon) + Title + Conditional Comments -->
          <div class="flex items-start justify-between gap-2">
            <div class="flex items-center gap-2 min-w-0 flex-1">
              {#if object.type === 'task' && object.task}
                {@render completionCheckbox(true)}
              {:else if object.type === 'transaction' && object.transaction}
                <button
                  type="button"
                  onclick={toggleObjectDone}
                  aria-label="Toggle completed"
                  class="mt-0.5 h-4 w-4 rounded-[4px] border-[1.5px] flex items-center justify-center shrink-0"
                  style="border-color: {object.transaction.direction === 'income' ? '#6BD968' : '#EF4444'};"
                >
                  {#if object.transaction.confirmed || isCompleted}
                    <UI_ICONS.Check size={11} class={object.transaction.direction === 'income' ? 'text-[#6BD968]' : 'text-[#EF4444]'} />
                  {/if}
                </button>
              {:else if object.type === 'habit'}
                {@render completionCheckbox(true)}
                <AppIcon
                  name={object.customIcon ?? 'flame'}
                  size={15}
                  color={objectColor ?? '#6BD968'}
                  class="shrink-0 mt-0.5"
                />
              {:else if object.type === 'person'}
                {@render completionCheckbox(true)}
                <span class="inline-flex items-center gap-1 shrink-0">
                  <span
                    class="h-6 w-6 rounded-full border-[1.5px] bg-[var(--surface-popover)] flex items-center justify-center text-[11px] font-semibold"
                    style="border-color: {objectColor ?? '#A78BFA'}; color: {objectColor ?? '#A78BFA'};"
                  >
                    {object.title.slice(0, 1)}
                  </span>
                  <AppIcon fallbackType="person" size={13} color={objectColor ?? '#8E8E93'} />
                </span>
              {:else}
                {@render completionCheckbox(true)}
                {#if object.customIcon}
                  <!-- Standard default icon hidden in medium/large; only customIcon is shown! -->
                  <AppIcon
                    name={object.customIcon}
                    size={15}
                    color={objectColor ?? getDefaultTypeColor(object.type)}
                    class="shrink-0 mt-0.5"
                  />
                {/if}
              {/if}

              <h3
                class="text-[14.5px] font-medium leading-snug whitespace-normal break-words {titleColorClass} {object.task?.status === 'done'
                  ? 'line-through opacity-55'
                  : isCompleted
                    ? 'opacity-60'
                    : ''}"
              >
                {object.title || i18n.t('task_editor.untitled')}
              </h3>
            </div>

            <!-- Right slot: energy indicator + conditional comments -->
            <div class="flex items-center gap-1.5 shrink-0">
              {#if object.task && object.task.energyKind !== 'neutral'}
                <span
                  class="inline-flex items-center gap-1"
                  title={`${i18n.t(`task.energy.${object.task.energyKind}`)} (${object.task.energyValue > 0 ? `+${object.task.energyValue}` : object.task.energyValue})`}
                >
                  <EnergyIcon kind={object.task.energyKind} active size={13} />
                </span>
              {/if}

              {#if object.commentsCount > 0}
                <span class="inline-flex items-center gap-1 rounded-full bg-[var(--surface-popover)] px-1.5 py-0.5 text-[11px] font-mono-num text-[var(--text-secondary)]">
                  <UI_ICONS.MessageSquare size={10} />
                  {object.commentsCount}
                </span>
              {/if}
            </div>
          </div>

          <!-- Type-specific content (Aligned strictly at left edge, zero indent under checkbox!) -->
          {#if object.parentObjectTitle}
            <div class="text-[11.5px] text-[var(--text-secondary)] truncate flex items-center gap-1">
              <span class="truncate">{object.parentObjectTitle}</span>
              <span>›</span>
            </div>
          {/if}

          {#if object.fileMissing}
            <div class="text-xs font-medium text-[var(--status-error)]">
              {i18n.t('object.file_not_found')}
            </div>
          {/if}

          {#if object.type === 'transaction' && object.transaction}
            <div class="flex flex-wrap items-center gap-2 text-[13px] font-mono-num">
              {#if object.transaction.direction === 'income'}
                <span class="text-[#6BD968] font-semibold">
                  +{i18n.formatCurrency(object.transaction.amount, object.transaction.currency)}
                </span>
                <span class="text-[var(--text-secondary)]">→ {object.transaction.toNodeName}</span>
              {:else if object.transaction.direction === 'expense'}
                <span class="text-[var(--text-secondary)]">{object.transaction.fromNodeName} →</span>
                <span class="text-[#EF4444] font-semibold">
                  -{i18n.formatCurrency(object.transaction.amount, object.transaction.currency)}
                </span>
              {:else}
                <span class="text-[var(--text-secondary)]">{object.transaction.fromNodeName} → {object.transaction.toNodeName}</span>
                <span class="text-[var(--text-primary)] font-semibold">
                  {i18n.formatCurrency(object.transaction.amount, object.transaction.currency)}
                </span>
              {/if}
              {#if object.transaction.isPlanned}
                <span class="rounded-full bg-[var(--cat-yellow-tint)] text-[var(--cat-yellow)] px-2 py-0.5 text-[10.5px] font-sans">
                  {i18n.t('budget.planned')}
                </span>
              {/if}
            </div>
          {/if}

          {#if object.type === 'habit' && object.habit}
            <div class="flex items-center justify-between gap-2">
              <div class="flex items-center gap-1">
                {#each weekLabels as lbl, idx}
                  {@const doneDay = object.habit.weekLog[idx]}
                  <button
                    type="button"
                    onclick={(e) => toggleHabit(e, idx)}
                    class="h-6 w-6 rounded-[7px] text-[10px] font-medium flex items-center justify-center transition-colors {doneDay
                      ? 'text-black font-semibold'
                      : 'bg-[var(--surface-popover)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
                    style={doneDay ? `background-color: ${objectColor ?? '#6BD968'};` : undefined}
                  >
                    {lbl}
                  </button>
                {/each}
              </div>
              <div class="flex items-center gap-2 text-xs font-mono-num shrink-0">
                <span class="text-[#FF7A00]">🔥 {i18n.t('object.streak_days', { count: object.habit.currentStreak })}</span>
                {#if viewMode === 'large'}
                  <span class="text-[var(--text-secondary)]">
                    {i18n.t('object.record_prefix', { count: object.habit.bestStreak })}
                  </span>
                {/if}
              </div>
            </div>
          {/if}

          {#if object.type === 'voice_note'}
            <div class="flex items-center gap-2.5 rounded-[10px] bg-[var(--surface-popover)]/60 px-2.5 py-1.5">
              <button
                type="button"
                onclick={(e) => {
                  e.stopPropagation();
                  voicePlaying = !voicePlaying;
                }}
                class="h-7 w-7 rounded-full flex items-center justify-center text-black shrink-0"
                style="background-color: {progressColor};"
              >
                {#if voicePlaying}
                  <UI_ICONS.Pause size={13} />
                {:else}
                  <UI_ICONS.Play size={13} />
                {/if}
              </button>
              <div class="flex-1 flex items-center gap-0.5 h-5 overflow-hidden">
                {#each [35, 65, 90, 50, 80, 45, 95, 70, 40, 85, 60, 30, 75, 55, 45, 80, 50, 35] as h, idx}
                  <span
                    class="flex-1 rounded-full transition-all"
                    style="height: {h}%; background-color: {idx < (voicePlaying ? 10 : 6) ? progressColor : '#3A3A3C'};"
                  ></span>
                {/each}
              </div>
              <span class="text-[11px] font-mono-num text-[var(--text-secondary)] shrink-0">
                {strMeta('durationLabel', '01:42 / 04:15')}
              </span>
            </div>
            {#if viewMode === 'large' && strMeta('transcriptSnippet')}
              <p class="text-xs italic text-[var(--text-secondary)]">
                "{strMeta('transcriptSnippet')}"
              </p>
            {/if}
          {/if}

          {#if object.type === 'meeting'}
            <div class="flex items-center justify-between gap-2 text-xs text-[var(--text-secondary)]">
              <span class="truncate">
                {strMeta('platform', 'Meet')} · {arrMeta('participants').slice(0, 2).join(', ')}
              </span>
              {#if viewMode === 'large' && arrMeta('participants').length > 2}
                <div class="flex items-center gap-1 shrink-0">
                  <div class="flex -space-x-1.5">
                    {#each arrMeta('participants').slice(0, 3) as p}
                      <span class="h-5 w-5 rounded-full bg-[var(--surface-popover)] border border-[var(--bg-base)] text-[9px] flex items-center justify-center text-[var(--text-primary)]">
                        {p.slice(0, 1)}
                      </span>
                    {/each}
                  </div>
                  <span>{i18n.t('object.participants_more', { count: arrMeta('participants').length - 2 })}</span>
                </div>
              {/if}
            </div>
          {/if}

          {#if object.type === 'book'}
            <div class="text-xs text-[var(--text-secondary)] flex items-center justify-between gap-2">
              <span class="truncate">
                {strMeta('author')}
                {#if viewMode === 'large' && strMeta('currentChapter')}
                  · {strMeta('currentChapter')}
                {/if}
              </span>
              {#if numMeta('pagesRead') !== null && numMeta('pagesTotal') !== null}
                <span class="font-mono-num shrink-0">
                  {i18n.t('object.pages_short', { read: numMeta('pagesRead') ?? 0, total: numMeta('pagesTotal') ?? 0 })}
                </span>
              {/if}
            </div>
            {#if viewMode === 'large' && strMeta('quote')}
              <blockquote class="border-l-2 border-[var(--accent)] pl-2 text-xs italic text-[var(--text-secondary)]">
                "{strMeta('quote')}"
              </blockquote>
            {/if}
          {/if}

          {#if object.type === 'link' && strMeta('url')}
            <div class="text-xs text-[var(--cat-blue)] truncate font-mono-num">
              {strMeta('url')}
            </div>
          {/if}

          {#if object.type === 'person'}
            <div class="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-[var(--text-secondary)]">
              {#if strMeta('role')}<span>{strMeta('role')}</span>{/if}
              {#if strMeta('handle')}<span class="text-[var(--cat-purple)] font-mono-num">{strMeta('handle')}</span>{/if}
              {#if viewMode === 'large' && strMeta('phone')}<span class="font-mono-num">{strMeta('phone')}</span>{/if}
            </div>
          {/if}

          {#if object.type === 'secret' && object.secret}
            <div class="flex items-center justify-between gap-2 rounded-[10px] bg-[var(--bg-base)]/70 border border-[var(--border-default)] px-2.5 py-1.5 text-xs font-mono-num">
              <span class="text-[var(--text-secondary)] truncate">
                {object.secret.hostOrLogin} · {secretRevealed ? 'ssh-ed25519 •••DEMO' : object.secret.maskedPreview}
              </span>
              {#if viewMode === 'large'}
                <button
                  type="button"
                  onclick={(e) => {
                    e.stopPropagation();
                    secretRevealed = !secretRevealed;
                  }}
                  class="inline-flex items-center gap-1 text-[var(--accent)] font-sans text-[11px] shrink-0"
                >
                  {#if secretRevealed}
                    <UI_ICONS.EyeOff size={12} />
                    <span>{i18n.t('object.hide_secret')}</span>
                  {:else}
                    <UI_ICONS.Eye size={12} />
                    <span>{i18n.t('object.reveal_secret')}</span>
                  {/if}
                </button>
              {/if}
            </div>
          {/if}

          {#if showDetails && object.description && object.type !== 'voice_note'}
            <p class="text-[12.5px] text-[var(--text-secondary)] {viewMode === 'medium' ? 'line-clamp-1' : 'line-clamp-3'}">
              {extractPlainText(object.description)}
            </p>
          {/if}

          <!-- Progress Bar -->
          {#if object.progressPct !== null && (viewMode === 'large' || object.type === 'book' || object.type === 'task')}
            <div class="flex items-center gap-2">
              <div class="flex-1 h-1.5 rounded-full bg-[var(--surface-popover)] overflow-hidden">
                <div
                  class="h-full rounded-full transition-all"
                  style="width: {Math.min(100, Math.max(0, object.progressPct))}%; background-color: {progressColor};"
                ></div>
              </div>
              <span class="text-[11px] font-mono-num text-[var(--text-secondary)] shrink-0">
                {Math.round(object.progressPct)}%{#if viewMode === 'large' && object.type === 'book' && numMeta('pagesTotal')} ({numMeta('pagesRead')}/{numMeta('pagesTotal')}){/if}
              </span>
            </div>
          {/if}

          <!-- Date & Tags Row (Section 3.1: 1 tag chip in medium, 🏷 N if >1; all tags in large) -->
          {#if dateDisplay.label || object.tags.length > 0}
            <div class="flex flex-wrap items-center justify-between gap-2 pt-0.5">
              <div class="flex flex-wrap items-center gap-1.5 min-w-0">
                {#if viewMode === 'medium'}
                  {#if object.tags.length === 1}
                    <span
                      class="rounded-full px-2 py-0.5 text-[11px] font-medium truncate max-w-[140px]"
                      style="background-color: color-mix(in srgb, {object.tags[0].color ?? '#F5B731'} 18%, #000); color: {object.tags[0].color ?? '#F5B731'};"
                    >
                      #{object.tags[0].name}
                    </span>
                  {:else if object.tags.length > 1}
                    <span class="inline-flex items-center gap-1 rounded-full bg-[var(--accent-tint)] text-[var(--accent)] px-2 py-0.5 text-[11px] font-mono-num">
                      <UI_ICONS.Tag size={10} />
                      {object.tags.length}
                    </span>
                  {/if}
                {:else}
                  {#each object.tags as tag (tag.id)}
                    <span
                      class="rounded-full px-2 py-0.5 text-[11px] font-medium"
                      style="background-color: color-mix(in srgb, {tag.color ?? '#F5B731'} 18%, #000); color: {tag.color ?? '#F5B731'};"
                    >
                      #{tag.name}
                    </span>
                  {/each}
                {/if}
              </div>

              {#if dateDisplay.label}
                <span class="text-[11.5px] font-mono-num {dateDisplay.colorClass} shrink-0">
                  {dateDisplay.label}
                </span>
              {/if}
            </div>
          {/if}

          <!-- Bottom Gray Info Row (Large mode) -->
          {#if viewMode === 'large' && (alarmCount > 0 || bellCount > 0 || numMeta('subtasksTotal') || numMeta('backlinks') || strMeta('pomodoroSessions') || strMeta('readTime') || strMeta('readTimeTotal') || strMeta('sizeLabel'))}
            <div class="flex flex-wrap items-center gap-3 pt-1 border-t border-[var(--border-default)]/70 text-[11px] font-mono-num text-[var(--text-secondary)]">
              {#if alarmCount > 0}
                <span class="inline-flex items-center gap-1">
                  <UI_ICONS.AlarmClock size={11} />
                  {#if alarmCount > 1}{alarmCount}{/if}
                </span>
              {/if}
              {#if bellCount > 0}
                <span class="inline-flex items-center gap-1">
                  <UI_ICONS.Bell size={11} />
                  {#if bellCount > 1}{bellCount}{/if}
                </span>
              {/if}
              {#if numMeta('subtasksTotal') !== null}
                <span class="inline-flex items-center gap-1">
                  <UI_ICONS.ListChecks size={11} />
                  {numMeta('subtasksDone') ?? 0}/{numMeta('subtasksTotal')}
                </span>
              {/if}
              {#if strMeta('pomodoroSessions')}
                <span class="inline-flex items-center gap-1">
                  <TomatoIcon size={13} />
                  <span>{strMeta('pomodoroSessions')}</span>
                </span>
              {/if}
              {#if numMeta('backlinks') !== null}
                <span>🔗 {numMeta('backlinks')}</span>
              {/if}
              {#if strMeta('readTime')}
                <span>📖 {strMeta('readTime')}</span>
              {/if}
              {#if strMeta('readTimeTotal')}
                <span>⏱ {strMeta('readTimeTotal')}</span>
              {/if}
              {#if object.type === 'file' && strMeta('sizeLabel')}
                <span class="inline-flex items-center gap-1">
                  <UI_ICONS.Paperclip size={11} />
                  {strMeta('sizeLabel')}
                </span>
              {/if}
            </div>
          {/if}
        </div>
      </div>
    </div>
  {/if}
</div>
