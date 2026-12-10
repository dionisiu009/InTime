<script lang="ts">
  import { untrack } from 'svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import ConfirmClearModal from './ConfirmClearModal.svelte';

  interface Props {
    initialRule: string;
    anchorDateTs?: number | null;
    onChange: (rule: string) => void;
    onClose: () => void;
  }

  let { initialRule, anchorDateTs = null, onChange, onClose }: Props = $props();

  let current = $state(untrack(() => initialRule || 'none'));
  let customEvery = $state(untrack(() => {
    const m = initialRule.match(/^custom:(\d+):/);
    return m ? Number(m[1]) : 2;
  }));
  let customUnit = $state<'days' | 'weeks' | 'months'>(untrack(() => {
    const m = initialRule.match(/^custom:\d+:(days|weeks|months)/);
    return (m?.[1] as 'days' | 'weeks' | 'months') ?? 'days';
  }));
  let showConfirmClear = $state(false);

  const anchorDate = $derived(anchorDateTs ? new Date(anchorDateTs * 1000) : new Date());
  const locMap: Record<string, string> = { uk: 'uk-UA', ru: 'ru-RU', en: 'en-US' };
  const loc = $derived(locMap[i18n.locale] ?? 'uk-UA');

  const weekdayHint = $derived(
    new Intl.DateTimeFormat(loc, { weekday: 'short' }).format(anchorDate).toLowerCase(),
  );
  const monthDayHint = $derived(anchorDate.getDate());
  const dateMonthHint = $derived(
    new Intl.DateTimeFormat(loc, { day: 'numeric', month: 'short' }).format(anchorDate),
  );

  function selectRule(rule: string) {
    current = rule;
    onChange(rule);
  }

  function applyCustom() {
    const rule = `custom:${Math.max(1, customEvery)}:${customUnit}`;
    current = rule;
    onChange(rule);
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="fixed inset-0 z-[80] bg-black/75 flex items-center justify-center p-4" onclick={onClose}>
  <div
    class="w-full max-w-[340px] rounded-[22px] bg-[#161616] border border-[var(--border-default)] p-5 animate-modal-pop shadow-2xl flex flex-col gap-3"
    onclick={(e) => e.stopPropagation()}
  >
    <!-- Header -->
    <div class="flex items-center gap-2 text-[17px] font-semibold text-[var(--text-primary)] mb-1">
      <UI_ICONS.Repeat size={18} class="text-[var(--accent)] shrink-0" />
      <span>{i18n.t('date_sheet.repeat')}</span>
    </div>

    <!-- Clean option list (no box backgrounds, orange text + checkmark) -->
    <div class="flex flex-col">
      <button
        type="button"
        onclick={() => selectRule('none')}
        class="w-full flex items-center justify-between py-2 text-left text-[14.5px] {current === 'none'
          ? 'text-[var(--accent)] font-medium'
          : 'text-[var(--text-primary)] hover:opacity-80'}"
      >
        <span>{i18n.t('date_sheet.rep.none')}</span>
        {#if current === 'none'}<UI_ICONS.Check size={16} class="text-[var(--accent)]" />{/if}
      </button>

      <button
        type="button"
        onclick={() => selectRule('daily')}
        class="w-full flex items-center justify-between py-2 text-left text-[14.5px] {current === 'daily'
          ? 'text-[var(--accent)] font-medium'
          : 'text-[var(--text-primary)] hover:opacity-80'}"
      >
        <span>{i18n.t('date_sheet.rep.daily')}</span>
        {#if current === 'daily'}<UI_ICONS.Check size={16} class="text-[var(--accent)]" />{/if}
      </button>

      <button
        type="button"
        onclick={() => selectRule('weekly')}
        class="w-full flex items-center justify-between py-2 text-left text-[14.5px] {current === 'weekly'
          ? 'text-[var(--accent)] font-medium'
          : 'text-[var(--text-primary)] hover:opacity-80'}"
      >
        <span>
          {i18n.t('date_sheet.rep.weekly')}
          <span class="text-[#8E8E93]">({weekdayHint})</span>
        </span>
        {#if current === 'weekly'}<UI_ICONS.Check size={16} class="text-[var(--accent)]" />{/if}
      </button>

      <button
        type="button"
        onclick={() => selectRule('monthly')}
        class="w-full flex items-center justify-between py-2 text-left text-[14.5px] {current === 'monthly'
          ? 'text-[var(--accent)] font-medium'
          : 'text-[var(--text-primary)] hover:opacity-80'}"
      >
        <span>
          {i18n.t('date_sheet.rep.monthly')}
          <span class="text-[#8E8E93]">({i18n.t('repeat.on_day', { day: monthDayHint })})</span>
        </span>
        {#if current === 'monthly'}<UI_ICONS.Check size={16} class="text-[var(--accent)]" />{/if}
      </button>

      <button
        type="button"
        onclick={() => selectRule('yearly')}
        class="w-full flex items-center justify-between py-2 text-left text-[14.5px] {current === 'yearly'
          ? 'text-[var(--accent)] font-medium'
          : 'text-[var(--text-primary)] hover:opacity-80'}"
      >
        <span>
          {i18n.t('date_sheet.rep.yearly')}
          <span class="text-[#8E8E93]">({i18n.t('repeat.on_date', { date: dateMonthHint })})</span>
        </span>
        {#if current === 'yearly'}<UI_ICONS.Check size={16} class="text-[var(--accent)]" />{/if}
      </button>

      <div class="border-t border-[var(--border-default)] my-1"></div>

      <button
        type="button"
        onclick={() => selectRule('workdays')}
        class="w-full flex items-center justify-between py-2 text-left text-[14.5px] {current === 'workdays'
          ? 'text-[var(--accent)] font-medium'
          : 'text-[var(--text-primary)] hover:opacity-80'}"
      >
        <span>
          {i18n.t('date_sheet.rep.workdays')}
          <span class="text-[#8E8E93]">({i18n.t('repeat.mon_fri')})</span>
        </span>
        {#if current === 'workdays'}<UI_ICONS.Check size={16} class="text-[var(--accent)]" />{/if}
      </button>

      <div class="border-t border-[var(--border-default)] my-1"></div>

      <button
        type="button"
        onclick={applyCustom}
        class="w-full flex items-center justify-between py-2 text-left text-[14.5px] {current.startsWith('custom:')
          ? 'text-[var(--accent)] font-medium'
          : 'text-[var(--text-primary)] hover:opacity-80'}"
      >
        <span>{i18n.t('repeat.custom')}</span>
        {#if current.startsWith('custom:')}<UI_ICONS.Check size={16} class="text-[var(--accent)]" />{/if}
      </button>

      {#if current.startsWith('custom:')}
        <div class="flex items-center gap-2 pt-1 pb-2">
          <input
            type="number"
            min="1"
            max="90"
            bind:value={customEvery}
            oninput={applyCustom}
            class="w-16 rounded-[8px] bg-[#222] border border-[var(--border-default)] px-2.5 py-1 text-[13px] font-mono-num text-[var(--accent)]"
          />
          <select
            bind:value={customUnit}
            onchange={applyCustom}
            class="flex-1 rounded-[8px] bg-[#222] border border-[var(--border-default)] px-2.5 py-1 text-[13px] text-[var(--text-primary)]"
          >
            <option value="days">{i18n.t('repeat.unit_days')}</option>
            <option value="weeks">{i18n.t('repeat.unit_weeks')}</option>
            <option value="months">{i18n.t('repeat.unit_months')}</option>
          </select>
        </div>
      {/if}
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

{#if showConfirmClear}
  <ConfirmClearModal
    onCancel={() => (showConfirmClear = false)}
    onConfirm={() => {
      current = 'none';
      onChange('none');
      showConfirmClear = false;
    }}
  />
{/if}
