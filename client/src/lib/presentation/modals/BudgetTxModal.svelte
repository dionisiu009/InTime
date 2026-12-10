<script lang="ts">
  import { untrack } from 'svelte';
  import { appStore } from '$lib/application/appStore.svelte';
  import { budgetStore } from '$lib/application/budgetStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { formatZoneDate } from '$lib/domain/dateColors';
  import { i18n } from '$lib/i18n/index.svelte';
  import { ipc } from '$lib/infrastructure/ipc';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';
  import TagPickerBottomSheet from './TagPickerBottomSheet.svelte';

  const nodes = $derived(budgetStore.overview?.nodes ?? []);
  const currency = $derived(budgetStore.overview?.currency ?? appStore.settings.currency);

  let fromId = $state(untrack(() => budgetStore.txFromNode?.id ?? ''));
  let toId = $state(untrack(() => budgetStore.txToNode?.id ?? ''));
  let expr = $state('0');
  let isConfirmed = $state(true);
  let comment = $state('');
  let counterpartyName = $state('');
  let newPersonName = $state('');
  let selectedTagIds = $state<string[]>([]);
  let txDateStr = $state(new Date().toISOString().slice(0, 10));
  let showDatePicker = $state(false);
  let showTagPicker = $state(false);
  let creatingPerson = $state(false);

  const fromNode = $derived(
    nodes.find((n) => n.id === fromId) ?? budgetStore.txFromNode,
  );
  const toNode = $derived(
    nodes.find((n) => n.id === toId) ?? budgetStore.txToNode,
  );
  const fromLabel = $derived(
    budgetStore.txFromLabel ??
      (fromNode?.kind === 'debt' ? i18n.t('budget.debts') : fromNode?.name ?? ''),
  );
  const toLabel = $derived(
    budgetStore.txToLabel ??
      (toNode?.kind === 'debt' ? i18n.t('budget.debts') : toNode?.name ?? ''),
  );
  const fromIcon = $derived(budgetStore.txFromIcon ?? fromNode?.icon ?? 'wallet');
  const fromColor = $derived(budgetStore.txFromColor ?? fromNode?.color ?? '#FF7A00');
  const isDebtTx = $derived(
    fromNode?.kind === 'debt' ||
      toNode?.kind === 'debt' ||
      fromNode?.kind === 'debt_in' ||
      toNode?.kind === 'debt_out',
  );

  const personObjects = $derived(
    workspaceStore.allObjects.filter((o) => o.type === 'person'),
  );
  const debtByPersonMap = $derived(
    new Map((budgetStore.overview?.debtSummary?.byPerson ?? []).map((p) => [p.name, p.netAmount])),
  );

  const selectedTags = $derived(
    workspaceStore.tags.filter((t) => selectedTagIds.includes(t.id)),
  );

  const formattedDateDisplay = $derived.by(() => {
    const ts = Math.floor(new Date(txDateStr + 'T12:00:00').getTime() / 1000);
    return formatZoneDate(ts, false).label || txDateStr;
  });

  function evaluateExpr(input: string): number {
    const cleaned = input
      .replaceAll('×', '*')
      .replaceAll('÷', '/')
      .replaceAll('−', '-')
      .replaceAll(',', '.')
      .replace(/\s+/g, '');
    const tokens = cleaned.match(/\d+(?:\.\d+)?|[+\-*/]/g);
    if (!tokens || tokens.length === 0) return 0;

    const stack: (number | string)[] = [];
    let i = 0;
    while (i < tokens.length) {
      const tok = tokens[i];
      if ((tok === '*' || tok === '/') && stack.length > 0 && i + 1 < tokens.length) {
        const left = Number(stack.pop());
        const right = Number(tokens[i + 1]);
        if (Number.isFinite(left) && Number.isFinite(right)) {
          stack.push(tok === '*' ? left * right : right === 0 ? 0 : left / right);
        }
        i += 2;
      } else if (tok === '+' || tok === '-') {
        stack.push(tok);
        i += 1;
      } else {
        stack.push(Number(tok) || 0);
        i += 1;
      }
    }

    let total = Number(stack[0]) || 0;
    for (let j = 1; j < stack.length - 1; j += 2) {
      const op = stack[j];
      const rhs = Number(stack[j + 1]) || 0;
      total = op === '-' ? total - rhs : total + rhs;
    }
    return Math.max(0, Math.round(total * 100) / 100);
  }

  const computedAmount = $derived(evaluateExpr(expr));
  const displayExpr = $derived(expr === '0' ? '' : expr.replace(/([+−×÷])/g, ' $1 '));

  function pressKey(k: string) {
    if (k === 'C') {
      expr = '0';
      return;
    }
    if (k === 'BACK') {
      expr = expr.length > 1 ? expr.slice(0, -1) : '0';
      return;
    }
    if (k === '=') {
      expr = String(computedAmount);
      return;
    }
    if (['+', '−', '×', '÷'].includes(k)) {
      const last = expr.slice(-1);
      if (['+', '−', '×', '÷'].includes(last)) {
        expr = expr.slice(0, -1) + k;
      } else {
        expr += k;
      }
      return;
    }
    if (k === ',') {
      const lastSegment = expr.split(/[+−×÷]/).pop() ?? '';
      if (lastSegment.includes(',') || lastSegment.includes('.')) return;
      expr += ',';
      return;
    }
    expr = expr === '0' ? k : expr + k;
  }

  async function addNewPerson() {
    const title = newPersonName.trim();
    if (!title || creatingPerson) return;
    creatingPerson = true;
    try {
      await ipc.createObject({
        type: 'person',
        title,
      });
      await workspaceStore.refreshAllObjects();
      counterpartyName = title;
      newPersonName = '';
    } catch (err) {
      appStore.showError(err);
    } finally {
      creatingPerson = false;
    }
  }

  function clearAll() {
    expr = '0';
    isConfirmed = true;
    comment = '';
    counterpartyName = '';
    selectedTagIds = [];
    txDateStr = new Date().toISOString().slice(0, 10);
  }

  async function submit() {
    if (!fromNode || !toNode || computedAmount <= 0) return;
    const ts = Math.floor(new Date(txDateStr + 'T12:00:00').getTime() / 1000);
    await budgetStore.submitTransaction({
      fromNodeId: fromNode.id,
      toNodeId: toNode.id,
      amount: computedAmount,
      isPlanned: !isConfirmed,
      txDate: ts,
      counterpartyName: isDebtTx && counterpartyName.trim() ? counterpartyName.trim() : null,
      comment: comment.trim() || null,
      tagIds: selectedTagIds,
      projectIds: budgetStore.txDefaultProjectId ? [budgetStore.txDefaultProjectId] : [],
    });
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="fixed inset-0 z-[65] bg-black/75 flex items-end sm:items-center justify-center p-0 sm:p-4"
  onclick={() => (budgetStore.txModalOpen = false)}
>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <section
    aria-label={i18n.t('type.transaction')}
    onclick={(e) => e.stopPropagation()}
    class="w-full max-w-md rounded-t-[22px] sm:rounded-[20px] bg-[#121214] border border-white/10 p-4 flex flex-col gap-3 max-h-[92vh] overflow-y-auto shadow-2xl"
  >
    <!-- Header matching mockup: ×  [Icon] From > To   ✓ -->
    <header class="flex items-center justify-between gap-2 pb-0.5">
      <div class="flex items-center gap-2.5 min-w-0">
        <button
          type="button"
          onclick={() => (budgetStore.txModalOpen = false)}
          aria-label={i18n.t('common.cancel')}
          class="text-[#8E8E93] hover:text-[var(--text-primary)] p-0.5"
        >
          <UI_ICONS.X size={18} />
        </button>

        <div class="flex items-center gap-1.5 min-w-0 text-[15px] font-medium">
          <AppIcon name={fromIcon} size={17} color={fromColor} class="shrink-0" />
          <span class="truncate text-[var(--text-primary)]">{fromLabel}</span>
          <UI_ICONS.ChevronRight size={14} class="text-[var(--accent)] shrink-0" />
          <span class="truncate text-[var(--accent)] font-semibold">{toLabel}</span>
        </div>
      </div>

      <button
        type="button"
        disabled={computedAmount <= 0}
        onclick={submit}
        aria-label={i18n.t('common.done')}
        class="p-1.5 text-[var(--accent)] hover:brightness-125 disabled:opacity-30 transition-all"
      >
        <UI_ICONS.Check size={20} strokeWidth={2.5} />
      </button>
    </header>

    <!-- Expression & Evaluated Amount Display -->
    <div class="rounded-[14px] bg-[#1A1A1D] border border-white/[0.06] px-4 py-3 flex flex-col items-end min-h-[72px] justify-center">
      {#if displayExpr}
        <span class="font-mono-num text-xs text-[#8E8E93]">{displayExpr}</span>
      {/if}
      <span class="font-mono-num text-[28px] leading-tight font-semibold text-[var(--text-primary)] tabular-nums">
        {i18n.formatCurrency(computedAmount, currency)}
      </span>
    </div>

    <!-- Calculator Keypad matching mockup #3 -->
    <div class="grid grid-cols-4 gap-1.5 font-mono-num text-[15px] font-medium">
      <button
        type="button"
        onclick={() => pressKey('C')}
        class="h-11 rounded-[10px] bg-[#1B1B1E] border border-white/[0.06] text-[#8E8E93] hover:bg-[#242428]"
      >
        C
      </button>
      <button
        type="button"
        onclick={() => pressKey('BACK')}
        aria-label="Backspace"
        class="h-11 rounded-[10px] bg-[#1B1B1E] border border-white/[0.06] text-[#8E8E93] hover:bg-[#242428] flex items-center justify-center"
      >
        <UI_ICONS.Delete size={17} />
      </button>
      <button
        type="button"
        onclick={() => pressKey('÷')}
        class="h-11 rounded-[10px] bg-[#1B1B1E] border border-white/[0.06] text-[var(--accent)] hover:bg-[#242428] text-lg"
      >
        ÷
      </button>
      <button
        type="button"
        onclick={() => pressKey('×')}
        class="h-11 rounded-[10px] bg-[#1B1B1E] border border-white/[0.06] text-[var(--accent)] hover:bg-[#242428] text-lg"
      >
        ×
      </button>

      {#each ['7', '8', '9'] as n}
        <button
          type="button"
          onclick={() => pressKey(n)}
          class="h-11 rounded-[10px] bg-[#1B1B1E] border border-white/[0.05] text-[var(--text-primary)] hover:bg-[#252529]"
        >
          {n}
        </button>
      {/each}
      <button
        type="button"
        onclick={() => pressKey('−')}
        class="h-11 rounded-[10px] bg-[#1B1B1E] border border-white/[0.06] text-[var(--accent)] hover:bg-[#242428] text-lg"
      >
        −
      </button>

      {#each ['4', '5', '6'] as n}
        <button
          type="button"
          onclick={() => pressKey(n)}
          class="h-11 rounded-[10px] bg-[#1B1B1E] border border-white/[0.05] text-[var(--text-primary)] hover:bg-[#252529]"
        >
          {n}
        </button>
      {/each}
      <button
        type="button"
        onclick={() => pressKey('+')}
        class="h-11 rounded-[10px] bg-[#1B1B1E] border border-white/[0.06] text-[var(--accent)] hover:bg-[#242428] text-lg"
      >
        +
      </button>

      {#each ['1', '2', '3'] as n}
        <button
          type="button"
          onclick={() => pressKey(n)}
          class="h-11 rounded-[10px] bg-[#1B1B1E] border border-white/[0.05] text-[var(--text-primary)] hover:bg-[#252529]"
        >
          {n}
        </button>
      {/each}
      <button
        type="button"
        onclick={() => pressKey('=')}
        class="row-span-2 rounded-[10px] bg-[var(--accent)]/15 border border-[var(--accent)]/70 text-[var(--accent)] font-bold text-lg hover:bg-[var(--accent)]/25"
      >
        =
      </button>

      <button
        type="button"
        onclick={() => pressKey('0')}
        class="col-span-2 h-11 rounded-[10px] bg-[#1B1B1E] border border-white/[0.05] text-[var(--text-primary)] hover:bg-[#252529]"
      >
        0
      </button>
      <button
        type="button"
        onclick={() => pressKey(',')}
        class="h-11 rounded-[10px] bg-[#1B1B1E] border border-white/[0.05] text-[var(--text-primary)] hover:bg-[#252529]"
      >
        ,
      </button>
    </div>

    <!-- Debt Counterparty Person Objects Picker -->
    {#if isDebtTx}
      <div class="rounded-[12px] bg-[#18181B] border border-white/[0.07] p-3 flex flex-col gap-2">
        <span class="text-[11px] font-medium text-[#8E8E93]">{i18n.t('budget.select_person')}</span>
        {#if personObjects.length > 0}
          <div class="flex flex-wrap gap-1.5">
            {#each personObjects as person (person.id)}
              {@const net = debtByPersonMap.get(person.title) ?? 0}
              {@const active = counterpartyName === person.title}
              <button
                type="button"
                onclick={() => (counterpartyName = person.title)}
                class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-xs border transition-colors {active
                  ? 'border-[var(--accent)] bg-[var(--accent-tint)] text-[var(--accent)]'
                  : 'border-white/10 bg-[#121214] text-[var(--text-primary)] hover:border-white/25'}"
              >
                <UI_ICONS.User size={11} />
                <span>{person.title}</span>
                {#if net !== 0}
                  <span class="font-mono-num text-[10.5px] {net > 0 ? 'text-[#6BD968]' : 'text-[#EF4444]'}">
                    {net > 0 ? '+' : '-'}{i18n.formatCurrency(Math.abs(net), currency)}
                  </span>
                {/if}
              </button>
            {/each}
          </div>
        {/if}
        <div class="flex items-center gap-1.5">
          <input
            type="text"
            bind:value={newPersonName}
            onkeydown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault();
                void addNewPerson();
              }
            }}
            placeholder={i18n.t('budget.new_person_placeholder')}
            class="flex-1 rounded-[8px] bg-[#121214] border border-white/10 px-2.5 py-1.5 text-xs text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent)]"
          />
          <button
            type="button"
            disabled={!newPersonName.trim() || creatingPerson}
            onclick={() => void addNewPerson()}
            class="rounded-[8px] bg-[var(--accent)] text-[var(--on-accent)] px-2.5 py-1.5 text-xs font-semibold disabled:opacity-40"
          >
            +
          </button>
        </div>
      </div>
    {/if}

    <!-- Settings Box: Date + Transaction Completed Checkbox -->
    <div class="rounded-[12px] bg-[#18181B] border border-white/[0.07] divide-y divide-white/[0.06] overflow-hidden">
      <button
        type="button"
        onclick={() => (showDatePicker = !showDatePicker)}
        class="w-full px-3.5 py-2.5 flex items-center justify-between text-xs hover:bg-white/[0.02]"
      >
        <span class="inline-flex items-center gap-2 text-[#A1A1AA]">
          <UI_ICONS.Calendar size={14} class="text-[var(--accent)]" />
          <span>{i18n.t('budget.date_label')}</span>
        </span>
        <span class="inline-flex items-center gap-1 text-[var(--text-primary)] font-medium">
          <span>{formattedDateDisplay}</span>
          <UI_ICONS.ChevronRight size={13} class="text-[#6E6E73]" />
        </span>
      </button>

      {#if showDatePicker}
        <div class="px-3.5 py-2 bg-[#141416] flex items-center justify-between gap-2">
          <input
            type="date"
            bind:value={txDateStr}
            class="rounded-[8px] bg-[#1D1D20] border border-white/10 px-2.5 py-1 text-xs font-mono-num text-[var(--text-primary)]"
          />
          <button
            type="button"
            onclick={() => {
              txDateStr = new Date().toISOString().slice(0, 10);
              showDatePicker = false;
            }}
            class="text-xs text-[var(--accent)] font-medium"
          >
            {i18n.t('common.today')}
          </button>
        </div>
      {/if}

      <button
        type="button"
        onclick={() => (isConfirmed = !isConfirmed)}
        class="w-full px-3.5 py-2.5 flex items-center justify-between text-xs hover:bg-white/[0.02]"
      >
        <span class="inline-flex items-center gap-2 text-[var(--text-primary)]">
          <UI_ICONS.Clock size={14} class="text-[#8E8E93]" />
          <span>{i18n.t('budget.tx_completed')}</span>
        </span>
        <span
          class="h-4.5 w-4.5 rounded-[5px] border-[1.6px] flex items-center justify-center transition-colors {isConfirmed
            ? 'border-[var(--accent)] bg-[var(--accent)]/15 text-[var(--accent)]'
            : 'border-[#6E6E73]'}"
        >
          {#if isConfirmed}
            <UI_ICONS.Check size={12} strokeWidth={2.8} />
          {/if}
        </span>
      </button>
    </div>

    <!-- Interactive Tags Row -->
    <div class="flex flex-wrap items-center gap-1.5">
      {#each selectedTags as tag (tag.id)}
        <button
          type="button"
          onclick={() => (selectedTagIds = selectedTagIds.filter((id) => id !== tag.id))}
          class="rounded-full px-2.5 py-0.5 text-[11px] font-medium"
          style="background-color: color-mix(in srgb, {tag.color ?? '#4B8BFF'} 22%, #000); color: {tag.color ?? '#4B8BFF'};"
        >
          #{tag.name}
        </button>
      {/each}
      <button
        type="button"
        onclick={() => (showTagPicker = true)}
        class="rounded-full px-2.5 py-0.5 text-[11px] bg-[#1B1B1E] border border-white/10 text-[#8E8E93] hover:text-[var(--text-primary)]"
      >
        + {i18n.t('type.tag')}
      </button>
    </div>

    <!-- Description Field -->
    <div class="rounded-[12px] bg-[#18181B] border border-white/[0.07] px-3 py-2 flex items-center gap-2">
      <UI_ICONS.SlidersHorizontal size={14} class="text-[#6E6E73] shrink-0" />
      <input
        type="text"
        bind:value={comment}
        placeholder={i18n.t('budget.description_placeholder')}
        class="w-full bg-transparent text-xs text-[var(--text-primary)] placeholder:text-[#6E6E73] focus:outline-none"
      />
    </div>

    <!-- Bottom Clear Action -->
    <button
      type="button"
      onclick={clearAll}
      class="w-full py-1.5 text-center text-xs font-medium text-[#EF4444] hover:brightness-125"
    >
      {i18n.t('budget.clear')}
    </button>
  </section>
</div>

{#if showTagPicker}
  <TagPickerBottomSheet
    initialSelectedIds={selectedTagIds}
    onChange={(ids) => (selectedTagIds = ids)}
    onApply={(ids) => {
      selectedTagIds = ids;
      showTagPicker = false;
    }}
    onClose={() => (showTagPicker = false)}
  />
{/if}
