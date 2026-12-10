<script lang="ts">
  import type { BudgetNodeDto, BudgetProjectSummaryDto, ObjectCardDto } from '$lib/domain/types';
  import { appStore } from '$lib/application/appStore.svelte';
  import { budgetStore, type BudgetSelection } from '$lib/application/budgetStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { formatZoneDate } from '$lib/domain/dateColors';
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';

  let innerWidth = $state(typeof window !== 'undefined' ? window.innerWidth : 1024);
  const pageSize = $derived(innerWidth < 640 ? 4 : 8);

  let incomePage = $state(0);
  let accountPage = $state(0);
  let lastWheelAt = 0;

  // Stillness-only long press state & universal drag-and-drop state
  let holdTimer: ReturnType<typeof setTimeout> | null = null;
  let longPressed = false;
  let holdStartX = 0;
  let holdStartY = 0;
  let dragSource = $state<BudgetSelection | null>(null);
  let dragOverKey = $state<string | null>(null);
  let touchDragging = false;

  // Empty-space swipe paging state for Income & Accounts strips
  let stripSwipeSection: 'income' | 'accounts' | null = null;
  let stripSwipeStartX = 0;
  let stripSwipeStartY = 0;

  const currency = $derived(budgetStore.overview?.currency ?? appStore.settings.currency);
  const locMap: Record<string, string> = { uk: 'uk-UA', ru: 'ru-RU', en: 'en-US' };
  const loc = $derived(locMap[i18n.locale] ?? 'uk-UA');

  const periodLabel = $derived.by(() => {
    const preset = budgetStore.rangePreset;
    if (preset === 'all') return i18n.t('budget.all_time');
    if (preset === 'last_month') return i18n.t('budget.last_month');
    if (preset === 'week') return i18n.t('budget.this_week');
    const s = budgetStore.rangeStartTs;
    const e = budgetStore.rangeEndTs;
    if (preset === 'month' && s) {
      const dt = new Date(s * 1000);
      return new Intl.DateTimeFormat(loc, { month: 'long', year: 'numeric' })
        .format(dt)
        .replace(/\s*р\.$/i, '')
        .replace(/\s*г\.$/i, '');
    }
    if (s && e) {
      const ds = new Date(s * 1000);
      const de = new Date(e * 1000);
      const f1 = new Intl.DateTimeFormat(loc, { day: 'numeric', month: 'short' }).format(ds);
      const f2 = new Intl.DateTimeFormat(loc, { day: 'numeric', month: 'short' }).format(de);
      return f1 === f2 ? f1 : `${f1} – ${f2}`;
    }
    return i18n.t('budget.this_month');
  });

  // Build unified item arrays for Section 1 (Income) and Section 2 (Accounts)
  type IncomeStripItem =
    | { kind: 'node'; key: string; node: BudgetNodeDto }
    | { kind: 'add_category'; key: string }
    | { kind: 'project'; key: string; project: BudgetProjectSummaryDto };

  type AccountStripItem =
    | { kind: 'node'; key: string; node: BudgetNodeDto }
    | { kind: 'add_account'; key: string }
    | { kind: 'add_goal'; key: string };

  const incomeItems = $derived.by<IncomeStripItem[]>(() => {
    const out: IncomeStripItem[] = budgetStore.incomeNodes.map((node) => ({
      kind: 'node',
      key: `node:${node.id}`,
      node,
    }));
    out.push({ kind: 'add_category', key: 'add:income' });
    for (const project of budgetStore.incomeProjects) {
      out.push({ kind: 'project', key: `proj-inc:${project.projectId}`, project });
    }
    return out;
  });

  const accountItems = $derived.by<AccountStripItem[]>(() => {
    const out: AccountStripItem[] = budgetStore.accountNodes.map((node) => ({
      kind: 'node',
      key: `node:${node.id}`,
      node,
    }));
    out.push({ kind: 'add_account', key: 'add:account' });
    for (const node of budgetStore.goalNodes) {
      out.push({ kind: 'node', key: `node:${node.id}`, node });
    }
    out.push({ kind: 'add_goal', key: 'add:goal' });
    if (budgetStore.debtNode) {
      out.push({
        kind: 'node',
        key: `node:${budgetStore.debtNode.id}`,
        node: budgetStore.debtNode,
      });
    }
    return out;
  });

  const incomeTotalPages = $derived(Math.max(1, Math.ceil(incomeItems.length / pageSize)));
  const accountTotalPages = $derived(Math.max(1, Math.ceil(accountItems.length / pageSize)));

  $effect(() => {
    if (incomePage >= incomeTotalPages) incomePage = incomeTotalPages - 1;
  });
  $effect(() => {
    if (accountPage >= accountTotalPages) accountPage = accountTotalPages - 1;
  });

  const visibleIncomeItems = $derived(
    incomeItems.slice(incomePage * pageSize, (incomePage + 1) * pageSize),
  );
  const visibleAccountItems = $derived(
    accountItems.slice(accountPage * pageSize, (accountPage + 1) * pageSize),
  );

  const debtSummary = $derived(
    budgetStore.overview?.debtSummary ?? { owedToMe: 0, iOwe: 0, byPerson: [] },
  );

  function fmtCurrencyCompact(amount: number): string {
    return i18n.formatCurrency(amount, currency);
  }

  function nodeDisplayName(node: BudgetNodeDto): string {
    if (node.kind === 'debt') return i18n.t('budget.debts');
    if (node.kind === 'debt_in') return i18n.t('budget.borrow');
    if (node.kind === 'debt_out') return i18n.t('budget.lend');
    return node.name;
  }

  function selectionKey(sel: BudgetSelection): string {
    return sel.kind === 'node'
      ? `node:${sel.id}`
      : `proj:${sel.section}:${sel.project.projectId}`;
  }

  function selectionMatches(a: BudgetSelection | null, b: BudgetSelection): boolean {
    if (!a) return false;
    return selectionKey(a) === selectionKey(b);
  }

  function dispatchRoute(src: BudgetSelection, dst: BudgetSelection) {
    if (selectionKey(src) === selectionKey(dst)) return;
    if (src.kind === 'node' && dst.kind === 'node') {
      budgetStore.openTransactionRoute(src.id, dst.id);
      return;
    }
    if (src.kind === 'project' && dst.kind === 'node') {
      budgetStore.openProjectTransactionRoute({ fromProject: src.project, toNodeId: dst.id });
      return;
    }
    if (src.kind === 'node' && dst.kind === 'project') {
      budgetStore.openProjectTransactionRoute({ fromNodeId: src.id, toProject: dst.project });
      return;
    }
    if (src.kind === 'project' && dst.kind === 'project') {
      budgetStore.openProjectTransactionRoute({
        fromProject: src.project,
        toProject: dst.project,
      });
    }
  }

  function cancelHold() {
    if (holdTimer) clearTimeout(holdTimer);
    holdTimer = null;
  }

  function onItemPointerDown(e: PointerEvent, sel: BudgetSelection) {
    if (e.button > 0) return;
    holdStartX = e.clientX;
    holdStartY = e.clientY;
    longPressed = false;
    cancelHold();

    if (e.pointerType === 'touch' && !budgetStore.editMode) {
      touchDragging = true;
      dragSource = sel;
    }

    holdTimer = setTimeout(() => {
      longPressed = true;
      touchDragging = false;
      dragSource = null;
      dragOverKey = null;
      budgetStore.editMode = true;
    }, 480);
  }

  function onItemPointerMove(e: PointerEvent) {
    if (holdTimer && Math.hypot(e.clientX - holdStartX, e.clientY - holdStartY) > 6) {
      cancelHold();
    }
    if (touchDragging && e.pointerType === 'touch') {
      const hit = document.elementFromPoint(e.clientX, e.clientY)?.closest('[data-budget-drop]') as HTMLElement | null;
      dragOverKey = hit?.dataset.budgetDrop ?? null;
    }
  }

  function onItemPointerUp(e: PointerEvent) {
    cancelHold();
    if (touchDragging && e.pointerType === 'touch') {
      const src = dragSource;
      const targetKey = dragOverKey;
      touchDragging = false;
      dragSource = null;
      dragOverKey = null;
      if (src && targetKey && targetKey !== selectionKey(src)) {
        const dst = resolveDropSelection(targetKey);
        if (dst) dispatchRoute(src, dst);
      }
    }
  }

  function resolveDropSelection(key: string): BudgetSelection | null {
    if (key.startsWith('node:')) {
      return { kind: 'node', id: key.slice(5) };
    }
    if (key.startsWith('proj:income:')) {
      const pid = key.slice('proj:income:'.length);
      const p = budgetStore.incomeProjects.find((x) => x.projectId === pid);
      return p ? { kind: 'project', section: 'income', project: p } : null;
    }
    if (key.startsWith('proj:expense:')) {
      const pid = key.slice('proj:expense:'.length);
      const p = budgetStore.expenseProjects.find((x) => x.projectId === pid);
      return p ? { kind: 'project', section: 'expense', project: p } : null;
    }
    return null;
  }

  function handleDragStart(e: DragEvent, sel: BudgetSelection) {
    cancelHold();
    if (budgetStore.editMode) {
      e.preventDefault();
      return;
    }
    dragSource = sel;
    e.dataTransfer?.setData('application/x-intime-budget-sel', JSON.stringify(sel));
  }

  function handleDrop(e: DragEvent, dst: BudgetSelection) {
    e.preventDefault();
    dragOverKey = null;
    let src = dragSource;
    const raw = e.dataTransfer?.getData('application/x-intime-budget-sel');
    if (raw) {
      try {
        src = JSON.parse(raw) as BudgetSelection;
      } catch {
        // fallback to in-memory dragSource
      }
    }
    dragSource = null;
    if (src) dispatchRoute(src, dst);
  }

  function handleSelectionOrClick(sel: BudgetSelection, onNormalOpen: () => void) {
    if (longPressed) {
      longPressed = false;
      return;
    }
    if (budgetStore.editMode) return;
    if (budgetStore.selectedSource) {
      if (selectionKey(budgetStore.selectedSource) !== selectionKey(sel)) {
        dispatchRoute(budgetStore.selectedSource, sel);
      } else {
        budgetStore.selectedSource = null;
        budgetStore.selectedSourceNodeId = null;
      }
      return;
    }
    onNormalOpen();
  }

  function handleStripWheel(e: WheelEvent, section: 'income' | 'accounts') {
    const total = section === 'income' ? incomeTotalPages : accountTotalPages;
    if (total <= 1) return;
    const delta = Math.abs(e.deltaY) >= Math.abs(e.deltaX) ? e.deltaY : e.deltaX;
    if (Math.abs(delta) < 4) return;
    e.preventDefault();
    const now = performance.now();
    if (now - lastWheelAt < 200) return;
    lastWheelAt = now;
    if (section === 'income') {
      incomePage = Math.min(total - 1, Math.max(0, incomePage + (delta > 0 ? 1 : -1)));
    } else {
      accountPage = Math.min(total - 1, Math.max(0, accountPage + (delta > 0 ? 1 : -1)));
    }
  }

  function onStripPointerDown(e: PointerEvent, section: 'income' | 'accounts') {
    if ((e.target as HTMLElement).closest('button[data-budget-node]')) return;
    stripSwipeSection = section;
    stripSwipeStartX = e.clientX;
    stripSwipeStartY = e.clientY;
  }

  function onStripPointerUp(e: PointerEvent, section: 'income' | 'accounts') {
    if (stripSwipeSection !== section) return;
    const dx = stripSwipeStartX - e.clientX;
    const dy = stripSwipeStartY - e.clientY;
    stripSwipeSection = null;
    if (Math.abs(dx) > 40 && Math.abs(dx) > Math.abs(dy)) {
      const dir = dx > 0 ? 1 : -1;
      if (section === 'income') {
        incomePage = Math.min(incomeTotalPages - 1, Math.max(0, incomePage + dir));
      } else {
        accountPage = Math.min(accountTotalPages - 1, Math.max(0, accountPage + dir));
      }
    }
  }

  function txAmountInfo(tx: ObjectCardDto): { text: string; colorClass: string } {
    const t = tx.transaction;
    if (!t) return { text: '', colorClass: 'text-[#E5E5EA]' };
    const sign = t.direction === 'income' ? '+' : t.direction === 'expense' ? '-' : '';
    const colorClass =
      t.direction === 'income'
        ? 'text-[#6BD968]'
        : t.direction === 'expense'
          ? 'text-[#EF4444]'
          : 'text-[#E5E5EA]';
    return {
      text: `${sign}${i18n.formatCurrency(t.amount, t.currency)}`,
      colorClass,
    };
  }

  const RING_R = 25;
  const RING_C = 2 * Math.PI * RING_R;
</script>

<svelte:window bind:innerWidth />

<div class="max-w-4xl mx-auto py-2 flex flex-col gap-6 bg-[var(--bg-base)]">
  <!-- Top Header: Бюджет + Period Picker -->
  <div class="flex items-center justify-between px-1">
    <h1 class="font-headline text-[24px] font-bold tracking-tight text-[var(--text-primary)]">
      {i18n.t('tool.budget')}
    </h1>
    <button
      type="button"
      onclick={() => (budgetStore.dateRangeModalOpen = true)}
      class="inline-flex items-center gap-1.5 text-[13.5px] font-medium text-[#A1A1AA] hover:text-[var(--text-primary)] capitalize transition-colors"
    >
      <span>{periodLabel}</span>
    </button>
  </div>

  <!-- 1. INCOME SECTION (Strictly single-row paged strip) -->
  <section class="flex flex-col gap-3">
    <div class="flex items-baseline gap-2.5 px-1">
      <h2 class="font-headline text-[16px] font-semibold text-[var(--text-primary)]">
        {i18n.t('budget.income')}
      </h2>
      <span class="font-mono-num text-[13px] text-[#8E8E93] tabular-nums">
        {fmtCurrencyCompact(budgetStore.overview?.totalIncomeMonth ?? 0)}
      </span>
    </div>

    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      onwheel={(e) => handleStripWheel(e, 'income')}
      onpointerdown={(e) => onStripPointerDown(e, 'income')}
      onpointerup={(e) => onStripPointerUp(e, 'income')}
      class="grid grid-cols-4 sm:grid-cols-8 gap-2 px-1 select-none"
    >
      {#each visibleIncomeItems as item (item.key)}
        {#if item.kind === 'add_category'}
          <div class="flex flex-col items-center gap-1 text-center">
            <span class="text-[11px] text-[#8E8E93] truncate w-full">{i18n.t('budget.category_word')}</span>
            <button
              type="button"
              onclick={() => budgetStore.openCreateNode('income')}
              class="h-14 w-14 rounded-full border border-dashed border-[#3A3A3C] text-[#8E8E93] hover:border-[var(--accent)] hover:text-[var(--accent)] flex items-center justify-center transition-colors"
            >
              <UI_ICONS.Plus size={20} />
            </button>
          </div>
        {:else if item.kind === 'node'}
          {@const node = item.node}
          {@const sel = { kind: 'node', id: node.id } satisfies BudgetSelection}
          {@const key = selectionKey(sel)}
          {@const isDrop = dragOverKey === key}
          {@const isPairSrc = selectionMatches(budgetStore.selectedSource, sel)}
          {@const col = node.color ?? '#6BD968'}
          <div class="flex flex-col items-center gap-1 text-center relative">
            <span class="text-[11px] font-medium text-[#A1A1AA] truncate w-full">
              {nodeDisplayName(node)}
            </span>

            <div class="relative">
              <button
                type="button"
                data-budget-node={key}
                data-budget-drop={key}
                draggable={!budgetStore.editMode}
                ondragstart={(e) => handleDragStart(e, sel)}
                ondragover={(e) => {
                  e.preventDefault();
                  dragOverKey = key;
                }}
                ondragleave={() => (dragOverKey = null)}
                ondrop={(e) => handleDrop(e, sel)}
                onpointerdown={(e) => onItemPointerDown(e, sel)}
                onpointermove={onItemPointerMove}
                onpointerup={onItemPointerUp}
                onpointercancel={cancelHold}
                onclick={() => handleSelectionOrClick(sel, () => void budgetStore.openNodeTransactions(node))}
                class="h-14 w-14 rounded-full bg-[#161618] border flex items-center justify-center transition-all {isDrop || isPairSrc
                  ? 'border-[var(--accent)] ring-2 ring-[var(--accent)]/40 scale-105'
                  : 'border-white/10 hover:border-white/25'}"
                style="color: {col};"
              >
                <AppIcon name={node.icon ?? 'banknote'} size={22} color={col} />
              </button>

              {#if budgetStore.editMode}
                {#if !node.isSystem}
                  <button
                    type="button"
                    onclick={() => void budgetStore.deleteNode(node.id)}
                    class="absolute -top-1 -left-1 h-5 w-5 rounded-full bg-[#EF4444] text-black text-xs font-bold flex items-center justify-center"
                  >
                    ×
                  </button>
                {/if}
                <button
                  type="button"
                  onclick={() => budgetStore.openEditNode(node)}
                  class="absolute -bottom-1 -right-1 h-5 w-5 rounded-full bg-[#242428] border border-white/15 text-white flex items-center justify-center"
                >
                  <UI_ICONS.Pencil size={10} />
                </button>
              {/if}
            </div>

            <span class="font-mono-num text-[12px] font-semibold text-[#F5F5F7] tabular-nums leading-tight">
              {fmtCurrencyCompact(node.actualAmount)}
            </span>
            {#if node.plannedAmount > 0}
              <span class="font-mono-num text-[10.5px] text-[#8E8E93] tabular-nums leading-tight">
                {fmtCurrencyCompact(node.plannedAmount)}
              </span>
            {/if}
          </div>
        {:else if item.kind === 'project'}
          {@const proj = item.project}
          {@const sel = { kind: 'project', section: 'income', project: proj } satisfies BudgetSelection}
          {@const key = selectionKey(sel)}
          {@const isDrop = dragOverKey === key}
          {@const isPairSrc = selectionMatches(budgetStore.selectedSource, sel)}
          {@const col = proj.color ?? '#4B8BFF'}
          <div class="flex flex-col items-center gap-1 text-center relative">
            <span class="text-[11px] font-medium text-[#A1A1AA] truncate w-full">
              {proj.title}
            </span>

            <div class="relative">
              <button
                type="button"
                data-budget-node={key}
                data-budget-drop={key}
                draggable={!budgetStore.editMode}
                ondragstart={(e) => handleDragStart(e, sel)}
                ondragover={(e) => {
                  e.preventDefault();
                  dragOverKey = key;
                }}
                ondragleave={() => (dragOverKey = null)}
                ondrop={(e) => handleDrop(e, sel)}
                onpointerdown={(e) => onItemPointerDown(e, sel)}
                onpointermove={onItemPointerMove}
                onpointerup={onItemPointerUp}
                onpointercancel={cancelHold}
                onclick={() => handleSelectionOrClick(sel, () => void budgetStore.openProjectTransactions(proj))}
                class="h-14 w-14 rounded-full border-[1.5px] flex items-center justify-center transition-all {isDrop || isPairSrc
                  ? 'ring-2 ring-[var(--accent)]/50 scale-105'
                  : 'hover:brightness-115'}"
                style="background-color: color-mix(in srgb, {col} 15%, #000); border-color: {col}; color: {col};"
              >
                <AppIcon name={proj.icon ?? 'folder'} size={22} color={col} />
              </button>

              {#if budgetStore.editMode}
                <button
                  type="button"
                  onclick={() => void budgetStore.toggleProjectPin(proj.projectId, false)}
                  aria-label="Unpin project"
                  class="absolute -top-1 -left-1 h-5 w-5 rounded-full bg-[#EF4444] text-black text-xs font-bold flex items-center justify-center"
                >
                  ×
                </button>
                <button
                  type="button"
                  onclick={() => void budgetStore.toggleProjectPin(proj.projectId, !proj.budgetPinned)}
                  aria-label="Pin project to budget"
                  class="absolute -top-1 -right-1 h-5 w-5 rounded-full border flex items-center justify-center transition-colors {proj.budgetPinned
                    ? 'bg-[#F5B731] border-[#F5B731] text-black'
                    : 'bg-[#242428] border-white/15 text-[#8E8E93]'}"
                >
                  <UI_ICONS.Pin size={10} />
                </button>
                <button
                  type="button"
                  onclick={() =>
                    (appStore.activeModal = {
                      kind: 'icon_picker',
                      target: 'project',
                      targetId: proj.projectId,
                      currentIcon: proj.icon,
                      currentColor: proj.color,
                    })}
                  class="absolute -bottom-1 -right-1 h-5 w-5 rounded-full bg-[#242428] border border-white/15 text-white flex items-center justify-center"
                >
                  <UI_ICONS.Pencil size={10} />
                </button>
              {/if}
            </div>

            <span class="font-mono-num text-[12px] font-semibold text-[#F5F5F7] tabular-nums leading-tight">
              {fmtCurrencyCompact(proj.incomeActual)}
            </span>
            {#if proj.expenseActual > 0 && proj.netProfit !== 0}
              <span
                class="font-mono-num text-[10.5px] font-semibold tabular-nums leading-tight {proj.netProfit > 0
                  ? 'text-[#6BD968]'
                  : 'text-[#EF4444]'}"
              >
                {proj.netProfit > 0 ? '+' : '-'}{fmtCurrencyCompact(Math.abs(proj.netProfit))}
              </span>
            {/if}
            {#if proj.incomePlanned > 0}
              <span class="font-mono-num text-[10.5px] text-[#8E8E93] tabular-nums leading-tight">
                {fmtCurrencyCompact(proj.incomePlanned)}
              </span>
            {/if}
          </div>
        {/if}
      {/each}
    </div>

    {#if incomeTotalPages > 1}
      <div class="flex items-center justify-center gap-1.5 pt-0.5">
        {#each Array.from({ length: incomeTotalPages }, (_, idx) => idx) as idx (idx)}
          <button
            type="button"
            onclick={() => (incomePage = idx)}
            aria-label={`Page ${idx + 1}`}
            class="h-1.5 rounded-full transition-all {incomePage === idx
              ? 'w-3 bg-[var(--accent)]'
              : 'w-1.5 bg-[#3A3A3C] hover:bg-[#6E6E73]'}"
          ></button>
        {/each}
      </div>
    {/if}
  </section>

  <!-- 2. ACCOUNTS & GOALS & DEBTS SECTION (Strictly single-row paged strip) -->
  <section class="flex flex-col gap-3">
    <div class="flex items-baseline gap-2.5 px-1">
      <h2 class="font-headline text-[16px] font-semibold text-[var(--text-primary)]">
        {i18n.t('budget.accounts')}
      </h2>
      <span class="font-mono-num text-[13px] text-[#8E8E93] tabular-nums">
        {fmtCurrencyCompact(budgetStore.overview?.totalAccountsBalance ?? 0)}
      </span>
    </div>

    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      onwheel={(e) => handleStripWheel(e, 'accounts')}
      onpointerdown={(e) => onStripPointerDown(e, 'accounts')}
      onpointerup={(e) => onStripPointerUp(e, 'accounts')}
      class="grid grid-cols-4 sm:grid-cols-8 gap-2 px-1 select-none"
    >
      {#each visibleAccountItems as item (item.key)}
        {#if item.kind === 'add_account'}
          <div class="flex flex-col items-center gap-1 text-center">
            <span class="text-[11px] text-[#8E8E93] truncate w-full">{i18n.t('budget.account_word')}</span>
            <button
              type="button"
              onclick={() => budgetStore.openCreateNode('account')}
              class="h-14 w-14 rounded-full border border-dashed border-[#3A3A3C] text-[#8E8E93] hover:border-[var(--accent)] hover:text-[var(--accent)] flex items-center justify-center transition-colors"
            >
              <UI_ICONS.Plus size={20} />
            </button>
          </div>
        {:else if item.kind === 'add_goal'}
          <div class="flex flex-col items-center gap-1 text-center">
            <span class="text-[11px] text-[#8E8E93] truncate w-full">{i18n.t('budget.goal_word')}</span>
            <button
              type="button"
              onclick={() => budgetStore.openCreateNode('goal')}
              class="h-14 w-14 rounded-full border border-dashed border-[#3A3A3C] text-[#8E8E93] hover:border-[var(--accent)] hover:text-[var(--accent)] flex items-center justify-center transition-colors"
            >
              <UI_ICONS.Plus size={20} />
            </button>
          </div>
        {:else}
          {@const node = item.node}
          {@const sel = { kind: 'node', id: node.id } satisfies BudgetSelection}
          {@const key = selectionKey(sel)}
          {@const isDrop = dragOverKey === key}
          {@const isPairSrc = selectionMatches(budgetStore.selectedSource, sel)}
          {@const isGoal = node.kind === 'goal'}
          {@const isDebt = node.kind === 'debt'}
          {@const col = node.color ?? (isDebt ? '#EF4444' : isGoal ? '#A78BFA' : '#4B8BFF')}
          {@const goalPct =
            isGoal && node.targetAmount > 0
              ? Math.max(0, Math.round((node.actualAmount / node.targetAmount) * 100))
              : 0}
          <div class="flex flex-col items-center gap-1 text-center relative">
            <span class="text-[11px] font-medium text-[#A1A1AA] truncate w-full">
              {nodeDisplayName(node)}
            </span>

            <div class="relative">
              {#if isGoal}
                <button
                  type="button"
                  data-budget-node={key}
                  data-budget-drop={key}
                  draggable={!budgetStore.editMode}
                  ondragstart={(e) => handleDragStart(e, sel)}
                  ondragover={(e) => {
                    e.preventDefault();
                    dragOverKey = key;
                  }}
                  ondragleave={() => (dragOverKey = null)}
                  ondrop={(e) => handleDrop(e, sel)}
                  onpointerdown={(e) => onItemPointerDown(e, sel)}
                  onpointermove={onItemPointerMove}
                  onpointerup={onItemPointerUp}
                  onpointercancel={cancelHold}
                  onclick={() => handleSelectionOrClick(sel, () => void budgetStore.openNodeTransactions(node))}
                  class="relative h-14 w-14 rounded-full bg-[#161618] flex flex-col items-center justify-center transition-all {isDrop || isPairSrc
                    ? 'ring-2 ring-[var(--accent)] scale-105'
                    : 'hover:brightness-110'}"
                >
                  <svg class="absolute inset-0 w-full h-full -rotate-90" viewBox="0 0 56 56">
                    <circle cx="28" cy="28" r={RING_R} fill="none" stroke="rgba(255,255,255,0.08)" stroke-width="2.5" />
                    {#if goalPct > 0}
                      <circle
                        cx="28"
                        cy="28"
                        r={RING_R}
                        fill="none"
                        stroke={col}
                        stroke-width="2.5"
                        stroke-linecap="round"
                        stroke-dasharray={RING_C}
                        stroke-dashoffset={RING_C * (1 - Math.min(100, goalPct) / 100)}
                      />
                    {/if}
                  </svg>
                  <AppIcon name={node.icon ?? 'flag'} size={16} color={col} />
                  <span class="text-[9px] font-mono-num text-[#A1A1AA] leading-none mt-0.5">{goalPct}%</span>
                </button>
              {:else if isDebt}
                <button
                  type="button"
                  data-budget-node={key}
                  data-budget-drop={key}
                  draggable={!budgetStore.editMode}
                  ondragstart={(e) => handleDragStart(e, sel)}
                  ondragover={(e) => {
                    e.preventDefault();
                    dragOverKey = key;
                  }}
                  ondragleave={() => (dragOverKey = null)}
                  ondrop={(e) => handleDrop(e, sel)}
                  onpointerdown={(e) => onItemPointerDown(e, sel)}
                  onpointermove={onItemPointerMove}
                  onpointerup={onItemPointerUp}
                  onpointercancel={cancelHold}
                  onclick={() => handleSelectionOrClick(sel, () => void budgetStore.openNodeTransactions(node))}
                  class="h-14 w-14 rounded-full border-[1.5px] flex items-center justify-center transition-all {isDrop || isPairSrc
                    ? 'ring-2 ring-[var(--accent)] scale-105'
                    : 'hover:brightness-115'}"
                  style="background-color: color-mix(in srgb, {col} 16%, #000); border-color: {col};"
                >
                  <AppIcon name={node.icon ?? 'scale'} size={22} color={col} />
                </button>
              {:else}
                <button
                  type="button"
                  data-budget-node={key}
                  data-budget-drop={key}
                  draggable={!budgetStore.editMode}
                  ondragstart={(e) => handleDragStart(e, sel)}
                  ondragover={(e) => {
                    e.preventDefault();
                    dragOverKey = key;
                  }}
                  ondragleave={() => (dragOverKey = null)}
                  ondrop={(e) => handleDrop(e, sel)}
                  onpointerdown={(e) => onItemPointerDown(e, sel)}
                  onpointermove={onItemPointerMove}
                  onpointerup={onItemPointerUp}
                  onpointercancel={cancelHold}
                  onclick={() => handleSelectionOrClick(sel, () => void budgetStore.openNodeTransactions(node))}
                  class="h-14 w-14 rounded-full flex items-center justify-center text-black transition-all {isDrop || isPairSrc
                    ? 'ring-3 ring-[var(--accent)] scale-105'
                    : 'hover:brightness-110'}"
                  style="background-color: {col};"
                >
                  <AppIcon name={node.icon ?? 'wallet'} size={22} color="#000000" />
                </button>
              {/if}

              {#if budgetStore.editMode}
                {#if !node.isSystem}
                  <button
                    type="button"
                    onclick={() => void budgetStore.deleteNode(node.id)}
                    class="absolute -top-1 -left-1 h-5 w-5 rounded-full bg-[#EF4444] text-black text-xs font-bold flex items-center justify-center"
                  >
                    ×
                  </button>
                {/if}
                <button
                  type="button"
                  onclick={() => budgetStore.openEditNode(node)}
                  class="absolute -bottom-1 -right-1 h-5 w-5 rounded-full bg-[#242428] border border-white/15 text-white flex items-center justify-center"
                >
                  <UI_ICONS.Pencil size={10} />
                </button>
              {/if}
            </div>

            {#if isDebt}
              {#if debtSummary.owedToMe <= 0 && debtSummary.iOwe <= 0}
                <span class="font-mono-num text-[12px] font-semibold text-[#F5F5F7] tabular-nums leading-tight">
                  {fmtCurrencyCompact(0)}
                </span>
              {:else}
                {#if debtSummary.owedToMe > 0}
                  <span class="font-mono-num text-[11.5px] font-semibold text-[#6BD968] tabular-nums leading-tight">
                    +{fmtCurrencyCompact(debtSummary.owedToMe)}
                  </span>
                {/if}
                {#if debtSummary.iOwe > 0}
                  <span class="font-mono-num text-[11.5px] font-semibold text-[#EF4444] tabular-nums leading-tight">
                    -{fmtCurrencyCompact(debtSummary.iOwe)}
                  </span>
                {/if}
              {/if}
            {:else if isGoal}
              <span class="font-mono-num text-[12px] font-semibold text-[#F5F5F7] tabular-nums leading-tight">
                {fmtCurrencyCompact(node.actualAmount)}
              </span>
              {#if node.targetAmount > 0}
                <span class="font-mono-num text-[10.5px] text-[#8E8E93] tabular-nums leading-tight">
                  {fmtCurrencyCompact(node.targetAmount)}
                </span>
              {/if}
            {:else}
              <span class="font-mono-num text-[12px] font-semibold text-[#F5F5F7] tabular-nums leading-tight">
                {fmtCurrencyCompact(node.actualAmount)}
              </span>
              {#if Math.abs(node.plannedAmount) > 0.005}
                <span
                  class="font-mono-num text-[10.5px] font-medium tabular-nums leading-tight {node.plannedAmount > 0
                    ? 'text-[#6BD968]'
                    : 'text-[#EF4444]'}"
                >
                  {node.plannedAmount > 0 ? '+' : '-'}{fmtCurrencyCompact(Math.abs(node.plannedAmount))}
                </span>
              {/if}
            {/if}
          </div>
        {/if}
      {/each}
    </div>

    {#if accountTotalPages > 1}
      <div class="flex items-center justify-center gap-1.5 pt-0.5">
        {#each Array.from({ length: accountTotalPages }, (_, idx) => idx) as idx (idx)}
          <button
            type="button"
            onclick={() => (accountPage = idx)}
            aria-label={`Page ${idx + 1}`}
            class="h-1.5 rounded-full transition-all {accountPage === idx
              ? 'w-3 bg-[var(--accent)]'
              : 'w-1.5 bg-[#3A3A3C] hover:bg-[#6E6E73]'}"
          ></button>
        {/each}
      </div>
    {/if}
  </section>

  <!-- 3. EXPENSES SECTION (Responsive Multi-Row Grid with Limit Rings + Projects) -->
  <section class="flex flex-col gap-3">
    <div class="flex items-baseline gap-2.5 px-1">
      <h2 class="font-headline text-[16px] font-semibold text-[var(--text-primary)]">
        {i18n.t('budget.expenses')}
      </h2>
      <span class="font-mono-num text-[13px] text-[#8E8E93] tabular-nums">
        {fmtCurrencyCompact(budgetStore.overview?.totalExpenseMonth ?? 0)}
      </span>
    </div>

    <div class="grid grid-cols-4 sm:grid-cols-6 md:grid-cols-8 gap-x-2 gap-y-4 px-1 select-none">
      {#each budgetStore.expenseNodes as node (node.id)}
        {@const sel = { kind: 'node', id: node.id } satisfies BudgetSelection}
        {@const key = selectionKey(sel)}
        {@const isDrop = dragOverKey === key}
        {@const isPairSrc = selectionMatches(budgetStore.selectedSource, sel)}
        {@const hasLimit = node.plannedMonthly > 0}
        {@const rawPct = hasLimit ? Math.round((node.actualAmount / node.plannedMonthly) * 100) : 0}
        {@const ringCol =
          rawPct > 200 ? '#EF4444' : rawPct > 100 ? '#FF7A00' : '#F5F5F7'}
        <div class="flex flex-col items-center gap-1 text-center relative">
          <span class="text-[11px] font-medium text-[#A1A1AA] truncate w-full">
            {nodeDisplayName(node)}
          </span>

          <div class="relative">
            <button
              type="button"
              data-budget-node={key}
              data-budget-drop={key}
              draggable={!budgetStore.editMode}
              ondragstart={(e) => handleDragStart(e, sel)}
              ondragover={(e) => {
                e.preventDefault();
                dragOverKey = key;
              }}
              ondragleave={() => (dragOverKey = null)}
              ondrop={(e) => handleDrop(e, sel)}
              onpointerdown={(e) => onItemPointerDown(e, sel)}
              onpointermove={onItemPointerMove}
              onpointerup={onItemPointerUp}
              onpointercancel={cancelHold}
              onclick={() => handleSelectionOrClick(sel, () => void budgetStore.openNodeTransactions(node))}
              class="relative h-14 w-14 rounded-full bg-[#161618] flex flex-col items-center justify-center transition-all {hasLimit
                ? ''
                : 'border border-white/10 hover:border-white/25'} {isDrop || isPairSrc
                ? 'ring-2 ring-[var(--accent)] scale-105'
                : 'hover:brightness-110'}"
            >
              {#if hasLimit}
                <svg class="absolute inset-0 w-full h-full -rotate-90" viewBox="0 0 56 56">
                  <circle cx="28" cy="28" r={RING_R} fill="none" stroke="rgba(255,255,255,0.08)" stroke-width="2.5" />
                  {#if rawPct > 0}
                    <circle
                      cx="28"
                      cy="28"
                      r={RING_R}
                      fill="none"
                      stroke={ringCol}
                      stroke-width="2.5"
                      stroke-linecap="round"
                      stroke-dasharray={RING_C}
                      stroke-dashoffset={RING_C * (1 - Math.min(100, rawPct) / 100)}
                    />
                  {/if}
                </svg>
                <AppIcon name={node.icon ?? 'shopping-cart'} size={17} color="#E5E5EA" />
                <span class="text-[9px] font-mono-num text-[#A1A1AA] leading-none mt-0.5">{rawPct}%</span>
              {:else}
                <AppIcon name={node.icon ?? 'shopping-cart'} size={21} color="#E5E5EA" />
              {/if}
            </button>

            {#if budgetStore.editMode}
              {#if !node.isSystem}
                <button
                  type="button"
                  onclick={() => void budgetStore.deleteNode(node.id)}
                  class="absolute -top-1 -left-1 h-5 w-5 rounded-full bg-[#EF4444] text-black text-xs font-bold flex items-center justify-center"
                >
                  ×
                </button>
              {/if}
              <button
                type="button"
                onclick={() => budgetStore.openEditNode(node)}
                class="absolute -bottom-1 -right-1 h-5 w-5 rounded-full bg-[#242428] border border-white/15 text-white flex items-center justify-center"
              >
                <UI_ICONS.Pencil size={10} />
              </button>
            {/if}
          </div>

          <span class="font-mono-num text-[12px] font-semibold text-[#F5F5F7] tabular-nums leading-tight">
            {fmtCurrencyCompact(node.actualAmount)}
          </span>
          {#if hasLimit}
            <span class="font-mono-num text-[10.5px] text-[#8E8E93] tabular-nums leading-tight">
              {fmtCurrencyCompact(node.plannedMonthly)}
            </span>
          {:else if node.plannedAmount > 0}
            <span class="font-mono-num text-[10.5px] text-[#8E8E93] tabular-nums leading-tight">
              {fmtCurrencyCompact(node.plannedAmount)}
            </span>
          {/if}
        </div>
      {/each}

      <!-- + Category (Expense) -->
      <div class="flex flex-col items-center gap-1 text-center">
        <span class="text-[11px] text-[#8E8E93] truncate w-full">{i18n.t('budget.category_word')}</span>
        <button
          type="button"
          onclick={() => budgetStore.openCreateNode('expense')}
          class="h-14 w-14 rounded-full border border-dashed border-[#3A3A3C] text-[#8E8E93] hover:border-[var(--accent)] hover:text-[var(--accent)] flex items-center justify-center transition-colors"
        >
          <UI_ICONS.Plus size={20} />
        </button>
      </div>

      <!-- Expense Projects -->
      {#each budgetStore.expenseProjects as proj (proj.projectId)}
        {@const sel = { kind: 'project', section: 'expense', project: proj } satisfies BudgetSelection}
        {@const key = selectionKey(sel)}
        {@const isDrop = dragOverKey === key}
        {@const isPairSrc = selectionMatches(budgetStore.selectedSource, sel)}
        {@const col = proj.color ?? '#4B8BFF'}
        <div class="flex flex-col items-center gap-1 text-center relative">
          <span class="text-[11px] font-medium text-[#A1A1AA] truncate w-full">
            {proj.title}
          </span>

          <div class="relative">
            <button
              type="button"
              data-budget-node={key}
              data-budget-drop={key}
              draggable={!budgetStore.editMode}
              ondragstart={(e) => handleDragStart(e, sel)}
              ondragover={(e) => {
                e.preventDefault();
                dragOverKey = key;
              }}
              ondragleave={() => (dragOverKey = null)}
              ondrop={(e) => handleDrop(e, sel)}
              onpointerdown={(e) => onItemPointerDown(e, sel)}
              onpointermove={onItemPointerMove}
              onpointerup={onItemPointerUp}
              onpointercancel={cancelHold}
              onclick={() => handleSelectionOrClick(sel, () => void budgetStore.openProjectTransactions(proj))}
              class="h-14 w-14 rounded-full border-[1.5px] flex items-center justify-center transition-all {isDrop || isPairSrc
                ? 'ring-2 ring-[var(--accent)]/50 scale-105'
                : 'hover:brightness-115'}"
              style="background-color: color-mix(in srgb, {col} 15%, #000); border-color: {col}; color: {col};"
            >
              <AppIcon name={proj.icon ?? 'folder'} size={22} color={col} />
            </button>

            {#if budgetStore.editMode}
              <button
                type="button"
                onclick={() => void budgetStore.toggleProjectPin(proj.projectId, false)}
                aria-label="Unpin project"
                class="absolute -top-1 -left-1 h-5 w-5 rounded-full bg-[#EF4444] text-black text-xs font-bold flex items-center justify-center"
              >
                ×
              </button>
              <button
                type="button"
                onclick={() => void budgetStore.toggleProjectPin(proj.projectId, !proj.budgetPinned)}
                aria-label="Pin project to budget"
                class="absolute -top-1 -right-1 h-5 w-5 rounded-full border flex items-center justify-center transition-colors {proj.budgetPinned
                  ? 'bg-[#F5B731] border-[#F5B731] text-black'
                  : 'bg-[#242428] border-white/15 text-[#8E8E93]'}"
              >
                <UI_ICONS.Pin size={10} />
              </button>
              <button
                type="button"
                onclick={() =>
                  (appStore.activeModal = {
                    kind: 'icon_picker',
                    target: 'project',
                    targetId: proj.projectId,
                    currentIcon: proj.icon,
                    currentColor: proj.color,
                  })}
                class="absolute -bottom-1 -right-1 h-5 w-5 rounded-full bg-[#242428] border border-white/15 text-white flex items-center justify-center"
              >
                <UI_ICONS.Pencil size={10} />
              </button>
            {/if}
          </div>

          <span class="font-mono-num text-[12px] font-semibold text-[#F5F5F7] tabular-nums leading-tight">
            {fmtCurrencyCompact(proj.expenseActual)}
          </span>
          {#if proj.incomeActual > 0 && proj.netProfit !== 0}
            <span
              class="font-mono-num text-[10.5px] font-semibold tabular-nums leading-tight {proj.netProfit > 0
                ? 'text-[#6BD968]'
                : 'text-[#EF4444]'}"
            >
              {proj.netProfit > 0 ? '+' : '-'}{fmtCurrencyCompact(Math.abs(proj.netProfit))}
            </span>
          {/if}
          {#if proj.expensePlanned > 0}
            <span class="font-mono-num text-[10.5px] text-[#8E8E93] tabular-nums leading-tight">
              {fmtCurrencyCompact(proj.expensePlanned)}
            </span>
          {/if}
        </div>
      {/each}

      <!-- + Project (Pin Picker) -->
      <div class="flex flex-col items-center gap-1 text-center">
        <span class="text-[11px] text-[#8E8E93] truncate w-full">{i18n.t('budget.project_word')}</span>
        <button
          type="button"
          onclick={() => (budgetStore.projectPickerOpen = true)}
          class="h-14 w-14 rounded-full border border-dashed border-[#3A3A3C] text-[#8E8E93] hover:border-[var(--accent)] hover:text-[var(--accent)] flex items-center justify-center transition-colors"
        >
          <UI_ICONS.Plus size={20} />
        </button>
      </div>
    </div>
  </section>

  <!-- Edit Mode Done Button -->
  {#if budgetStore.editMode}
    <div class="flex justify-center pt-1">
      <button
        type="button"
        onclick={() => (budgetStore.editMode = false)}
        class="rounded-full bg-[var(--accent)] text-[var(--on-accent)] px-8 py-2 text-sm font-semibold"
      >
        {i18n.t('common.done')}
      </button>
    </div>
  {/if}

  <!-- 4. CLEAN TRANSPARENT TRANSACTIONS FEED (No card background, no top border, no divider lines) -->
  <section class="flex flex-col gap-2 pt-1">
    <div class="flex items-center justify-between px-1">
      <h3 class="text-xs font-medium uppercase tracking-wider text-[var(--text-secondary)]">
        {i18n.t('type.transaction')}
      </h3>
      <span class="font-mono-num text-xs text-[var(--text-secondary)] tabular-nums">
        {budgetStore.overview?.totalTransactionsCount ?? 0}
      </span>
    </div>

    {#if (budgetStore.overview?.recentTransactions.length ?? 0) === 0}
      <p class="text-xs text-[#6E6E73] px-1 py-2">
        {i18n.t('budget.no_transactions')}
      </p>
    {:else}
      <div class="flex flex-col">
        {#each budgetStore.overview?.recentTransactions ?? [] as tx (tx.id)}
          {@const amt = txAmountInfo(tx)}
          {@const confirmed = Boolean(tx.transaction?.confirmed)}
          {@const txTs = tx.transaction?.txDate ?? tx.createdAt}
          <div
            role="button"
            tabindex="0"
            onclick={() => workspaceStore.openObjectEditor(tx.id)}
            onkeydown={(e) => {
              if (e.key === 'Enter') workspaceStore.openObjectEditor(tx.id);
            }}
            class="w-full flex items-center justify-between gap-3 px-1.5 py-2 rounded-[10px] hover:bg-white/[0.04] transition-colors cursor-pointer"
          >
            <div class="flex items-center gap-2.5 min-w-0 flex-1">
              <button
                type="button"
                onclick={(e) => {
                  e.stopPropagation();
                  void budgetStore.toggleTransactionConfirmed(tx.id, !confirmed);
                }}
                aria-label="Toggle confirmed"
                class="h-4 w-4 rounded-[4px] border-[1.5px] flex items-center justify-center shrink-0 transition-colors {confirmed
                  ? 'border-[var(--accent)] bg-[var(--accent)]/15 text-[var(--accent)]'
                  : 'border-[#6E6E73] hover:border-[var(--text-primary)]'}"
              >
                {#if confirmed}
                  <UI_ICONS.Check size={11} strokeWidth={2.6} />
                {/if}
              </button>

              <div class="min-w-0 flex-1">
                <div class="flex items-center gap-1.5 min-w-0">
                  <span class="text-[13px] font-medium text-[var(--text-primary)] truncate">
                    {tx.title}
                  </span>
                  {#if tx.transaction?.counterpartyName}
                    <span class="text-[11px] text-[#A1A1AA] shrink-0">
                      · {tx.transaction.counterpartyName}
                    </span>
                  {/if}
                </div>
                {#if tx.description || tx.tags.length > 0}
                  <div class="flex flex-wrap items-center gap-1.5 text-[11px] text-[#8E8E93] truncate">
                    {#if tx.description}
                      <span class="truncate">{tx.description}</span>
                    {/if}
                    {#each tx.tags.slice(0, 3) as tg (tg.id)}
                      <span style="color: {tg.color ?? '#8E8E93'};">#{tg.name}</span>
                    {/each}
                  </div>
                {/if}
              </div>
            </div>

            <div class="flex flex-col items-end shrink-0">
              <span class="font-mono-num text-[13px] font-semibold tabular-nums {amt.colorClass}">
                {amt.text}
              </span>
              <span class="text-[10.5px] font-mono-num text-[#6E6E73]">
                {formatZoneDate(txTs, false).label}
              </span>
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </section>
</div>

<!-- Node / Project Transaction History Sheet -->
{#if budgetStore.nodeHistoryNode || budgetStore.historyProject}
  {@const node = budgetStore.nodeHistoryNode}
  {@const proj = budgetStore.historyProject}
  {@const sheetTitle = node ? nodeDisplayName(node) : proj?.title ?? ''}
  {@const sheetIcon = (node ? node.icon : proj?.icon) ?? 'wallet'}
  {@const sheetColor = (node ? node.color : proj?.color) ?? '#FF7A00'}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fixed inset-0 z-50 bg-black/75 flex items-end sm:items-center justify-center p-0 sm:p-4"
    onclick={() => {
      budgetStore.nodeHistoryNode = null;
      budgetStore.historyProject = null;
    }}
  >
    <div
      class="w-full max-w-lg rounded-t-[20px] sm:rounded-[16px] bg-[#121214] border border-[var(--border-default)] p-5 flex flex-col gap-3 max-h-[80vh]"
      onclick={(e) => e.stopPropagation()}
    >
      <div class="flex items-center justify-between gap-2">
        <div class="flex items-center gap-2">
          <AppIcon name={sheetIcon} size={18} color={sheetColor} />
          <h3 class="font-headline text-base font-semibold">{sheetTitle}</h3>
        </div>
        <div class="flex items-center gap-2">
          <button
            type="button"
            onclick={() => {
              if (node) {
                const id = node.id;
                budgetStore.nodeHistoryNode = null;
                budgetStore.selectedSourceNodeId = id;
                budgetStore.selectedSource = { kind: 'node', id };
              } else if (proj) {
                const p = proj;
                budgetStore.historyProject = null;
                budgetStore.selectedSource = { kind: 'project', section: 'expense', project: p };
              }
              appStore.showToast(i18n.t('budget.tap_hint'));
            }}
            class="rounded-full bg-[var(--accent)] text-[var(--on-accent)] px-3 py-1 text-xs font-semibold"
          >
            + {i18n.t('type.transaction')}
          </button>
          <button
            type="button"
            onclick={() => {
              budgetStore.nodeHistoryNode = null;
              budgetStore.historyProject = null;
            }}
            class="text-sm text-[var(--text-secondary)]"
          >
            ✕
          </button>
        </div>
      </div>

      {#if node?.kind === 'debt' && debtSummary.byPerson.length > 0}
        <div class="flex flex-wrap gap-1.5">
          {#each debtSummary.byPerson as p (p.name)}
            <span class="inline-flex items-center gap-1.5 rounded-full bg-[#18181B] border border-white/10 px-2.5 py-1 text-xs">
              <span>{p.name}</span>
              <span class="font-mono-num font-semibold {p.netAmount > 0 ? 'text-[#6BD968]' : 'text-[#EF4444]'}">
                {p.netAmount > 0 ? '+' : '-'}{fmtCurrencyCompact(Math.abs(p.netAmount))}
              </span>
            </span>
          {/each}
        </div>
      {/if}

      <div class="flex-1 overflow-y-auto flex flex-col gap-1">
        {#each budgetStore.nodeTransactions as tx (tx.id)}
          {@const amt = txAmountInfo(tx)}
          <div class="flex items-center justify-between gap-2 px-2 py-1.5 rounded-[8px] hover:bg-white/[0.04]">
            <button
              type="button"
              onclick={() => workspaceStore.openObjectEditor(tx.id)}
              class="min-w-0 flex-1 text-left"
            >
              <div class="text-xs font-medium text-[var(--text-primary)] truncate">{tx.title}</div>
              {#if tx.transaction?.counterpartyName || tx.description}
                <div class="text-[11px] text-[#8E8E93] truncate">
                  {[tx.transaction?.counterpartyName, tx.description].filter(Boolean).join(' · ')}
                </div>
              {/if}
            </button>
            <span class="font-mono-num text-xs font-semibold {amt.colorClass}">{amt.text}</span>
          </div>
        {/each}
        {#if budgetStore.nodeTransactions.length === 0}
          <p class="text-xs text-[#6E6E73] py-6 text-center">{i18n.t('budget.no_transactions')}</p>
        {/if}
      </div>
    </div>
  </div>
{/if}
