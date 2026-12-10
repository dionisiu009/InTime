<script lang="ts">
  import { untrack } from 'svelte';
  import type { ReminderInfo } from '$lib/domain/types';
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import ConfirmClearModal from './ConfirmClearModal.svelte';

  interface Props {
    initialReminders: ReminderInfo[];
    targetDateTs?: number | null;
    onChange: (reminders: ReminderInfo[]) => void;
    onClose: () => void;
  }

  let {
    initialReminders,
    targetDateTs = null,
    onChange,
    onClose,
  }: Props = $props();

  const RECENT_STORAGE_KEY = 'intime_recent_custom_notif_offsets';

  const PRESETS: { offset: number; labelKey: string }[] = [
    { offset: 0, labelKey: 'date_sheet.notif.at_time' },
    { offset: 5, labelKey: 'date_sheet.notif.5m' },
    { offset: 30, labelKey: 'date_sheet.notif.30m' },
    { offset: 60, labelKey: 'date_sheet.notif.1h' },
    { offset: 1440, labelKey: 'date_sheet.notif.1d' },
    { offset: -1, labelKey: 'date_sheet.notif.at_end' },
  ];

  function loadRecents(): number[] {
    try {
      const raw = localStorage.getItem(RECENT_STORAGE_KEY);
      if (!raw) return [195]; // default recent example: "3ч 15мин" (195m)
      const parsed = JSON.parse(raw);
      return Array.isArray(parsed)
        ? parsed.filter((n): n is number => typeof n === 'number')
        : [195];
    } catch {
      return [195];
    }
  }

  function saveRecents(list: number[]) {
    try {
      localStorage.setItem(RECENT_STORAGE_KEY, JSON.stringify(list.slice(0, 4)));
    } catch {
      // ignore storage quota errors
    }
  }

  let selectedOffsets = $state<number[]>(
    untrack(() => initialReminders.map((r) => r.offsetMinutes)),
  );
  let persistentAlarm = $state(
    untrack(() => initialReminders.some((r) => r.kind === 'alarm')),
  );
  let recents = $state<number[]>(loadRecents());

  let showCustom = $state(false);
  let showConfirmClear = $state(false);
  let showCustomClear = $state(false);

  // Custom notification picker state (matches Screenshot 11)
  let customUnit = $state<'day' | 'week'>('day');
  let customCountIdx = $state(1); // default "за 1 день"
  let customHour = $state(9);
  let customMin = $state(0);

  const UNIT_COUNTS = Array.from({ length: 31 }, (_, i) => i);
  const HOURS = Array.from({ length: 24 }, (_, i) => i);
  const MINS = Array.from({ length: 60 }, (_, i) => i);

  function emit(offsets: number[], alarm: boolean) {
    const unique = [...new Set(offsets)];
    const kind = alarm ? 'alarm' : 'bell';
    onChange(unique.map((offsetMinutes) => ({ kind, offsetMinutes })));
  }

  function selectNone() {
    selectedOffsets = [];
    emit([], persistentAlarm);
  }

  function toggleOffset(offset: number) {
    if (selectedOffsets.includes(offset)) {
      selectedOffsets = selectedOffsets.filter((o) => o !== offset);
    } else {
      selectedOffsets = [...selectedOffsets, offset];
    }
    emit(selectedOffsets, persistentAlarm);
  }

  function togglePersistent() {
    persistentAlarm = !persistentAlarm;
    emit(selectedOffsets, persistentAlarm);
  }

  function formatCustomLabel(offsetMin: number): string {
    const abs = Math.max(0, Math.abs(offsetMin));
    const days = Math.floor(abs / 1440);
    const rem = abs % 1440;
    const hrs = Math.floor(rem / 60);
    const mins = rem % 60;
    const parts: string[] = [];
    if (days > 0) parts.push(`${days} ${i18n.t('custom_notif.day_short')}`);
    if (hrs > 0) parts.push(`${hrs} ${i18n.t('duration_modal.hour_word')}`);
    if (mins > 0) parts.push(`${mins} ${i18n.t('duration_modal.min_word')}`);
    if (parts.length === 0) return i18n.t('date_sheet.notif.at_time');
    return `${i18n.t('custom_notif.before_prefix')} ${parts.join(' ')}`;
  }

  const customComputedOffset = $derived.by(() => {
    const multDays = customUnit === 'week' ? customCountIdx * 7 : customCountIdx;
    if (!targetDateTs) {
      return multDays * 1440 + customHour * 60 + customMin;
    }
    const targetDt = new Date(targetDateTs * 1000);
    const notifDt = new Date(
      targetDt.getFullYear(),
      targetDt.getMonth(),
      targetDt.getDate() - multDays,
      customHour,
      customMin,
      0,
    );
    return Math.max(0, Math.round((targetDateTs * 1000 - notifDt.getTime()) / 60_000));
  });

  const isCustomPast = $derived.by(() => {
    const multDays = customUnit === 'week' ? customCountIdx * 7 : customCountIdx;
    const baseDt = targetDateTs ? new Date(targetDateTs * 1000) : new Date();
    const notifDt = new Date(
      baseDt.getFullYear(),
      baseDt.getMonth(),
      baseDt.getDate() - multDays,
      customHour,
      customMin,
      0,
    );
    return notifDt.getTime() < Date.now();
  });

  function countLabel(idx: number): string {
    if (customUnit === 'day') {
      if (idx === 0) return i18n.t('custom_notif.on_day');
      return i18n.t('custom_notif.before_days', { count: idx });
    }
    if (idx === 0) return i18n.t('custom_notif.on_week');
    return i18n.t('custom_notif.before_weeks', { count: idx });
  }

  // Vertical swipe/wheel helper factory
  let wheelDragKey: string | null = null;
  let wheelDragY = 0;
  let wheelBaseIdx = 0;

  function makeVerticalPickerHandlers(
    key: string,
    getVal: () => number,
    setVal: (v: number) => void,
    maxVal: number,
  ) {
    return {
      onpointerdown: (e: PointerEvent) => {
        wheelDragKey = key;
        wheelDragY = e.clientY;
        wheelBaseIdx = getVal();
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
      },
      onpointermove: (e: PointerEvent) => {
        if (wheelDragKey !== key) return;
        const delta = Math.round((wheelDragY - e.clientY) / 28);
        setVal(Math.min(maxVal, Math.max(0, wheelBaseIdx + delta)));
      },
      onpointerup: () => {
        if (wheelDragKey === key) wheelDragKey = null;
      },
      onpointercancel: () => {
        if (wheelDragKey === key) wheelDragKey = null;
      },
      onwheel: (e: WheelEvent) => {
        e.preventDefault();
        if (Math.abs(e.deltaY) < 4) return;
        const step = e.deltaY > 0 ? 1 : -1;
        setVal(Math.min(maxVal, Math.max(0, getVal() + step)));
      },
    };
  }

  const countHandlers = makeVerticalPickerHandlers('c', () => customCountIdx, (v) => (customCountIdx = v), UNIT_COUNTS.length - 1);
  const hourHandlers = makeVerticalPickerHandlers('h', () => customHour, (v) => (customHour = v), 23);
  const minHandlers = makeVerticalPickerHandlers('m', () => customMin, (v) => (customMin = v), 59);

  function saveCustomNotification() {
    const offset = customComputedOffset;
    if (!selectedOffsets.includes(offset)) {
      selectedOffsets = [...selectedOffsets, offset];
    }
    const nextRecents = [offset, ...recents.filter((r) => r !== offset)].slice(0, 4);
    recents = nextRecents;
    saveRecents(nextRecents);
    emit(selectedOffsets, persistentAlarm);
    showCustom = false;
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="fixed inset-0 z-[80] bg-black/75 flex items-center justify-center p-4" onclick={onClose}>
  <div
    class="w-full max-w-[340px] max-h-[85vh] overflow-y-auto rounded-[22px] bg-[#161616] border border-[var(--border-default)] p-5 animate-modal-pop shadow-2xl flex flex-col gap-3"
    onclick={(e) => e.stopPropagation()}
  >
    <!-- Header -->
    <div class="flex items-center gap-2 text-[17px] font-semibold text-[var(--text-primary)] mb-1">
      <UI_ICONS.AlarmClock size={18} class="text-[var(--accent)] shrink-0" />
      <span>{i18n.t('date_sheet.notifications')}</span>
    </div>

    <!-- Preset List (NO box backgrounds; accent text + right checkmark) -->
    <div class="flex flex-col">
      <button
        type="button"
        onclick={selectNone}
        class="w-full flex items-center justify-between py-2 text-left text-[14.5px] transition-colors {selectedOffsets.length === 0
          ? 'text-[var(--accent)] font-medium'
          : 'text-[var(--text-primary)] hover:opacity-80'}"
      >
        <span>{i18n.t('date_sheet.notif.none')}</span>
        {#if selectedOffsets.length === 0}
          <UI_ICONS.Check size={16} class="text-[var(--accent)]" />
        {/if}
      </button>

      {#each PRESETS as p (p.offset)}
        {@const active = selectedOffsets.includes(p.offset)}
        <button
          type="button"
          onclick={() => toggleOffset(p.offset)}
          class="w-full flex items-center justify-between py-2 text-left text-[14.5px] transition-colors {active
            ? 'text-[var(--accent)] font-medium'
            : 'text-[var(--text-primary)] hover:opacity-80'}"
        >
          <span>{i18n.t(p.labelKey)}</span>
          {#if active}
            <UI_ICONS.Check size={16} class="text-[var(--accent)]" />
          {/if}
        </button>
      {/each}

      <button
        type="button"
        onclick={() => (showCustom = true)}
        class="w-full flex items-center justify-between py-2 text-left text-[14.5px] text-[var(--text-primary)] hover:opacity-80"
      >
        <span>{i18n.t('custom_notif.trigger')}</span>
        <UI_ICONS.ChevronRight size={15} class="text-[var(--text-secondary)]" />
      </button>
    </div>

    <!-- Recents Section -->
    {#if recents.length > 0}
      <div class="border-t border-[var(--border-default)] pt-2.5 flex flex-col gap-1">
        <span class="text-[11.5px] text-[var(--text-secondary)]">{i18n.t('custom_notif.recent')}</span>
        {#each recents as rOffset (rOffset)}
          {@const active = selectedOffsets.includes(rOffset)}
          <button
            type="button"
            onclick={() => toggleOffset(rOffset)}
            class="w-full flex items-center justify-between py-1.5 text-left text-[14px] transition-colors {active
              ? 'text-[var(--accent)] font-medium'
              : 'text-[var(--text-primary)] hover:opacity-80'}"
          >
            <span>{formatCustomLabel(rOffset)}</span>
            {#if active}
              <UI_ICONS.Check size={15} class="text-[var(--accent)]" />
            {/if}
          </button>
        {/each}
      </div>
    {/if}

    <!-- Persistent Reminder Switch -->
    <div class="border-t border-[var(--border-default)] pt-3 flex items-center justify-between gap-2">
      <span class="text-[13.5px] text-[var(--text-primary)]">{i18n.t('date_sheet.persistent_alarm')}</span>
      <button
        type="button"
        role="switch"
        aria-checked={persistentAlarm}
        aria-label={i18n.t('date_sheet.persistent_alarm')}
        onclick={togglePersistent}
        class="h-6 w-11 rounded-full p-0.5 flex items-center transition-colors {persistentAlarm
          ? 'bg-[var(--accent)] justify-end'
          : 'bg-[#333] justify-start'}"
      >
        <span class="h-5 w-5 rounded-full bg-white shadow"></span>
      </button>
    </div>

    <!-- Footer: Очистить / Готово -->
    <div class="flex items-center justify-between pt-2">
      <button
        type="button"
        onclick={() => (showConfirmClear = true)}
        class="text-[14px] font-medium text-[#EF4444] hover:underline py-1"
      >
        {i18n.t('common.clear')}
      </button>
      <button
        type="button"
        onclick={onClose}
        class="text-[14px] font-semibold text-[var(--accent)] hover:brightness-110 py-1 px-1"
      >
        {i18n.t('common.done')}
      </button>
    </div>
  </div>
</div>

<!-- Custom Notifications Modal (Screenshot 11: Day/Week tabs + 3 scrollable wheel columns) -->
{#if showCustom}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="fixed inset-0 z-[85] bg-black/75 flex items-center justify-center p-4" onclick={() => (showCustom = false)}>
    <div
      class="w-full max-w-[340px] rounded-[22px] bg-[#161616] border border-[var(--border-default)] p-5 animate-modal-pop shadow-2xl flex flex-col gap-4"
      onclick={(e) => e.stopPropagation()}
    >
      <!-- Tabs: День | Неделя -->
      <div class="flex items-center gap-6 border-b border-[var(--border-default)]">
        <button
          type="button"
          onclick={() => (customUnit = 'day')}
          class="pb-2 text-[15px] font-semibold border-b-2 transition-colors {customUnit === 'day'
            ? 'text-[var(--accent)] border-[var(--accent)]'
            : 'text-[var(--text-secondary)] border-transparent hover:text-[var(--text-primary)]'}"
        >
          {i18n.t('custom_notif.tab_day')}
        </button>
        <button
          type="button"
          onclick={() => {
            customUnit = 'week';
            if (customCountIdx === 0) customCountIdx = 1;
          }}
          class="pb-2 text-[15px] font-semibold border-b-2 transition-colors {customUnit === 'week'
            ? 'text-[var(--accent)] border-[var(--accent)]'
            : 'text-[var(--text-secondary)] border-transparent hover:text-[var(--text-primary)]'}"
        >
          {i18n.t('custom_notif.tab_week')}
        </button>
      </div>

      <!-- 3 Swipeable Vertical Wheel Pickers -->
      <div class="grid grid-cols-3 gap-2 items-center py-2">
        <!-- Day/Week Offset Column -->
        <div
          role="slider"
          tabindex="0"
          aria-label={i18n.t('custom_notif.tab_day')}
          aria-valuemin={0}
          aria-valuemax={30}
          aria-valuenow={customCountIdx}
          class="relative h-44 overflow-hidden select-none touch-none cursor-ns-resize"
          onpointerdown={countHandlers.onpointerdown}
          onpointermove={countHandlers.onpointermove}
          onpointerup={countHandlers.onpointerup}
          onpointercancel={countHandlers.onpointercancel}
          onwheel={countHandlers.onwheel}
        >
          <div
            class="absolute inset-x-0 top-1/2 transition-transform duration-150 ease-out"
            style="transform: translateY({-(customCountIdx * 34)}px);"
          >
            {#each UNIT_COUNTS as val (val)}
              {@const diff = Math.abs(val - customCountIdx)}
              <button
                type="button"
                onclick={() => (customCountIdx = val)}
                class="absolute inset-x-0 -translate-y-1/2 h-8 text-center text-[13.5px] transition-all {diff === 0
                  ? 'text-[var(--text-primary)] font-semibold scale-105'
                  : diff === 1
                    ? 'text-[#8E8E93]'
                    : 'text-[#48484A]'}"
                style="top: {val * 34}px;"
              >
                {countLabel(val)}
              </button>
            {/each}
          </div>
        </div>

        <!-- Hours Column -->
        <div
          role="slider"
          tabindex="0"
          aria-label="Hours"
          aria-valuemin={0}
          aria-valuemax={23}
          aria-valuenow={customHour}
          class="relative h-44 overflow-hidden select-none touch-none cursor-ns-resize"
          onpointerdown={hourHandlers.onpointerdown}
          onpointermove={hourHandlers.onpointermove}
          onpointerup={hourHandlers.onpointerup}
          onpointercancel={hourHandlers.onpointercancel}
          onwheel={hourHandlers.onwheel}
        >
          <div
            class="absolute inset-x-0 top-1/2 transition-transform duration-150 ease-out"
            style="transform: translateY({-(customHour * 34)}px);"
          >
            {#each HOURS as h (h)}
              {@const diff = Math.abs(h - customHour)}
              <button
                type="button"
                onclick={() => (customHour = h)}
                class="absolute inset-x-0 -translate-y-1/2 h-8 text-center font-mono-num text-[14.5px] transition-all {diff === 0
                  ? 'text-[var(--text-primary)] font-semibold scale-105'
                  : diff === 1
                    ? 'text-[#8E8E93]'
                    : 'text-[#48484A]'}"
                style="top: {h * 34}px;"
              >
                {String(h).padStart(2, '0')}
              </button>
            {/each}
          </div>
        </div>

        <!-- Minutes Column -->
        <div
          role="slider"
          tabindex="0"
          aria-label="Minutes"
          aria-valuemin={0}
          aria-valuemax={59}
          aria-valuenow={customMin}
          class="relative h-44 overflow-hidden select-none touch-none cursor-ns-resize"
          onpointerdown={minHandlers.onpointerdown}
          onpointermove={minHandlers.onpointermove}
          onpointerup={minHandlers.onpointerup}
          onpointercancel={minHandlers.onpointercancel}
          onwheel={minHandlers.onwheel}
        >
          <div
            class="absolute inset-x-0 top-1/2 transition-transform duration-150 ease-out"
            style="transform: translateY({-(customMin * 34)}px);"
          >
            {#each MINS as m (m)}
              {@const diff = Math.abs(m - customMin)}
              <button
                type="button"
                onclick={() => (customMin = m)}
                class="absolute inset-x-0 -translate-y-1/2 h-8 text-center font-mono-num text-[14.5px] transition-all {diff === 0
                  ? 'text-[var(--text-primary)] font-semibold scale-105'
                  : diff === 1
                    ? 'text-[#8E8E93]'
                    : 'text-[#48484A]'}"
                style="top: {m * 34}px;"
              >
                {String(m).padStart(2, '0')}
              </button>
            {/each}
          </div>
        </div>
      </div>

      {#if isCustomPast}
        <div class="text-[12.5px] text-[#EF4444]">
          {i18n.t('custom_notif.past_warning')}
        </div>
      {/if}

      <div class="flex items-center justify-between pt-1">
        <button
          type="button"
          onclick={() => (showCustomClear = true)}
          class="text-[14px] font-medium text-[#EF4444] hover:underline py-1"
        >
          {i18n.t('common.clear')}
        </button>
        <button
          type="button"
          onclick={saveCustomNotification}
          class="text-[14px] font-semibold text-[var(--accent)] hover:brightness-110 py-1 px-1"
        >
          {i18n.t('common.done')}
        </button>
      </div>
    </div>
  </div>
{/if}

{#if showConfirmClear}
  <ConfirmClearModal
    onCancel={() => (showConfirmClear = false)}
    onConfirm={() => {
      selectedOffsets = [];
      emit([], persistentAlarm);
      showConfirmClear = false;
    }}
  />
{/if}

{#if showCustomClear}
  <ConfirmClearModal
    onCancel={() => (showCustomClear = false)}
    onConfirm={() => {
      customCountIdx = 0;
      customHour = 9;
      customMin = 0;
      showCustomClear = false;
    }}
  />
{/if}
