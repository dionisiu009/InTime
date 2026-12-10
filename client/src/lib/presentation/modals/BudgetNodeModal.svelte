<script lang="ts">
  import { untrack } from 'svelte';
  import { budgetStore } from '$lib/application/budgetStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { ACCENT_SWATCHES } from '$lib/infrastructure/icons';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';

  const FINANCE_ICONS = [
    'wallet',
    'banknote',
    'credit-card',
    'hand-coins',
    'shopping-cart',
    'dollar-sign',
    'trending-up',
    'home',
    'coffee',
    'laptop',
    'cpu',
    'server',
    'briefcase',
    'target',
    'heart',
    'dumbbell',
    'plane',
    'book-open',
    'graduation-cap',
    'sparkles',
    'star',
    'flame',
    'scale',
    'zap',
  ];

  let name = $state(untrack(() => budgetStore.editingNode?.name ?? ''));
  let color = $state(
    untrack(
      () =>
        budgetStore.editingNode?.color ??
        (budgetStore.newNodeKind === 'income'
          ? '#6BD968'
          : budgetStore.newNodeKind === 'account'
            ? '#4B8BFF'
            : budgetStore.newNodeKind === 'goal'
              ? '#FF7A00'
              : '#EF4444'),
    ),
  );
  let icon = $state(
    untrack(
      () =>
        budgetStore.editingNode?.icon ??
        (budgetStore.newNodeKind === 'income'
          ? 'banknote'
          : budgetStore.newNodeKind === 'account'
            ? 'wallet'
            : budgetStore.newNodeKind === 'goal'
              ? 'target'
              : 'shopping-cart'),
    ),
  );
  let plannedMonthly = $state(untrack(() => budgetStore.editingNode?.plannedMonthly ?? 0));
  let targetAmount = $state(untrack(() => budgetStore.editingNode?.targetAmount ?? 0));

  async function save() {
    if (!name.trim()) return;
    await budgetStore.saveNode({
      name: name.trim(),
      color,
      icon,
      plannedMonthly: Number(plannedMonthly) || 0,
      targetAmount: Number(targetAmount) || 0,
    });
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="fixed inset-0 z-[70] bg-black/75 flex items-end sm:items-center justify-center p-0 sm:p-4"
  onclick={() => (budgetStore.nodeModalOpen = false)}
>
  <div
    class="w-full max-w-sm rounded-t-[20px] sm:rounded-[18px] bg-[#121214] border border-[var(--border-default)] p-5 flex flex-col gap-4 max-h-[88vh] overflow-y-auto"
    onclick={(e) => e.stopPropagation()}
  >
    <h3 class="font-headline text-lg font-semibold">
      {budgetStore.editingNode ? i18n.t('common.edit') : i18n.t('common.create')}
    </h3>

    <input
      type="text"
      bind:value={name}
      placeholder={i18n.t('budget.node_name')}
      class="w-full rounded-[10px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3 py-2 text-sm text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent)]"
    />

    <!-- Color swatches -->
    <div class="flex flex-wrap items-center gap-2">
      {#each ACCENT_SWATCHES as sw}
        <button
          type="button"
          onclick={() => (color = sw)}
          aria-label={sw}
          class="h-6 w-6 rounded-full transition-transform {color === sw ? 'ring-2 ring-white scale-110' : ''}"
          style="background-color: {sw};"
        ></button>
      {/each}
    </div>

    <!-- Icon Grid -->
    <div class="grid grid-cols-6 gap-2">
      {#each FINANCE_ICONS as ic}
        <button
          type="button"
          onclick={() => (icon = ic)}
          aria-label={ic}
          class="h-10 rounded-[10px] flex items-center justify-center border transition-colors {icon === ic
            ? 'border-[var(--accent)] bg-[var(--accent-tint)]'
            : 'border-white/5 bg-[#18181B] hover:border-white/20'}"
          style="color: {icon === ic ? color : '#8E8E93'};"
        >
          <AppIcon name={ic} size={18} color={icon === ic ? color : '#8E8E93'} />
        </button>
      {/each}
    </div>

    {#if budgetStore.newNodeKind === 'goal'}
      <label class="flex flex-col gap-1 text-xs text-[var(--text-secondary)]">
        <span>{i18n.t('budget.target_amount')}</span>
        <input
          type="number"
          bind:value={targetAmount}
          class="rounded-[10px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3 py-2 text-sm font-mono-num text-[var(--text-primary)]"
        />
      </label>
    {:else if budgetStore.newNodeKind === 'income' || budgetStore.newNodeKind === 'expense'}
      <label class="flex flex-col gap-1 text-xs text-[var(--text-secondary)]">
        <span>{budgetStore.newNodeKind === 'expense' ? i18n.t('budget.monthly_limit') : i18n.t('budget.planned_monthly')}</span>
        <input
          type="number"
          bind:value={plannedMonthly}
          class="rounded-[10px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3 py-2 text-sm font-mono-num text-[var(--text-primary)]"
        />
      </label>
    {/if}

    <div class="flex items-center justify-end gap-2 pt-1">
      <button
        type="button"
        onclick={() => (budgetStore.nodeModalOpen = false)}
        class="rounded-[10px] bg-[var(--surface-card)] border border-[var(--border-default)] px-4 py-2 text-xs"
      >
        {i18n.t('common.cancel')}
      </button>
      <button
        type="button"
        onclick={save}
        class="rounded-[10px] bg-[var(--accent)] text-[var(--on-accent)] px-5 py-2 text-xs font-semibold"
      >
        {i18n.t('common.save')}
      </button>
    </div>
  </div>
</div>
