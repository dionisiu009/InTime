<script lang="ts">
  import { untrack } from 'svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';

  interface Props {
    initialSignedAmount: number;
    currency: string;
    onApply: (signedAmount: number) => void;
    onClose: () => void;
  }

  let { initialSignedAmount, currency, onApply, onClose }: Props = $props();

  let isIncome = $state(untrack(() => initialSignedAmount > 0));
  let expr = $state(untrack(() => String(Math.abs(initialSignedAmount) || 0)));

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
  const currencySymbol = $derived(currency === 'UAH' ? '₴' : currency === 'EUR' ? '€' : '$');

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
    const ops = ['+', '−', '×', '÷'];
    if (ops.includes(k)) {
      const last = expr.slice(-1);
      expr = ops.includes(last) ? expr.slice(0, -1) + k : expr + k;
      return;
    }
    if (k === ',') {
      const lastSegment = expr.split(/[+−×÷]/).pop() ?? '';
      if (!lastSegment.includes('.') && !lastSegment.includes(',')) {
        expr += '.';
      }
      return;
    }
    expr = expr === '0' ? k : expr + k;
  }

  function applyAndClose() {
    const signed = isIncome ? computedAmount : -computedAmount;
    onApply(signed);
    onClose();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="fixed inset-0 z-[80] bg-black/75 flex items-center justify-center p-4"
  onclick={applyAndClose}
>
  <div
    class="w-full max-w-[360px] rounded-[20px] bg-[#141416] border border-[#2C2C30] p-4 flex flex-col gap-3 animate-modal-pop shadow-2xl"
    onclick={(e) => e.stopPropagation()}
  >
    <div class="flex items-center justify-between">
      <div class="inline-flex rounded-full bg-black border border-[#2C2C30] p-0.5 text-xs">
        <button
          type="button"
          onclick={() => (isIncome = false)}
          class="rounded-full px-3 py-1 font-medium transition-colors {!isIncome
            ? 'bg-[var(--status-error-tint)] text-[var(--status-error)]'
            : 'text-[#8E8E93]'}"
        >
          {i18n.t('editor.expense')}
        </button>
        <button
          type="button"
          onclick={() => (isIncome = true)}
          class="rounded-full px-3 py-1 font-medium transition-colors {isIncome
            ? 'bg-[#6BD968]/15 text-[#6BD968]'
            : 'text-[#8E8E93]'}"
        >
          {i18n.t('editor.income')}
        </button>
      </div>

      <button
        type="button"
        onclick={applyAndClose}
        aria-label={i18n.t('common.done')}
        class="h-8 w-8 rounded-full flex items-center justify-center text-[var(--accent)] hover:bg-[var(--accent-tint)]"
      >
        <UI_ICONS.Check size={18} />
      </button>
    </div>

    <!-- Calculator Screen -->
    <div class="rounded-[14px] bg-black border border-[#2C2C30] px-4 py-3 text-right">
      <div class="text-xs font-mono-num text-[#8E8E93] min-h-[16px] truncate">
        {displayExpr}
      </div>
      <div
        class="text-[28px] font-semibold font-mono-num tracking-tight mt-0.5 {isIncome
          ? 'text-[#6BD968]'
          : 'text-[#EF4444]'}"
      >
        {isIncome ? '+' : '−'} {computedAmount.toLocaleString()} {currencySymbol}
      </div>
    </div>

    <!-- Keypad -->
    <div class="grid grid-cols-4 gap-1.5">
      <button type="button" onclick={() => pressKey('C')} class="h-11 rounded-[10px] bg-[#1C1C1E] text-sm font-medium text-[#9A9EA7] hover:text-white">C</button>
      <button type="button" onclick={() => pressKey('BACK')} class="h-11 rounded-[10px] bg-[#1C1C1E] flex items-center justify-center text-[#9A9EA7] hover:text-white">
        <UI_ICONS.Delete size={16} />
      </button>
      <button type="button" onclick={() => pressKey('÷')} class="h-11 rounded-[10px] bg-[#1C1C1E] text-base font-medium text-[var(--accent)]">÷</button>
      <button type="button" onclick={() => pressKey('×')} class="h-11 rounded-[10px] bg-[#1C1C1E] text-base font-medium text-[var(--accent)]">×</button>

      {#each ['7', '8', '9'] as k}
        <button type="button" onclick={() => pressKey(k)} class="h-11 rounded-[10px] bg-[#1C1C1E] text-base font-mono-num text-white hover:bg-[#262629]">{k}</button>
      {/each}
      <button type="button" onclick={() => pressKey('−')} class="h-11 rounded-[10px] bg-[#1C1C1E] text-base font-medium text-[var(--accent)]">−</button>

      {#each ['4', '5', '6'] as k}
        <button type="button" onclick={() => pressKey(k)} class="h-11 rounded-[10px] bg-[#1C1C1E] text-base font-mono-num text-white hover:bg-[#262629]">{k}</button>
      {/each}
      <button type="button" onclick={() => pressKey('+')} class="h-11 rounded-[10px] bg-[#1C1C1E] text-base font-medium text-[var(--accent)]">+</button>

      {#each ['1', '2', '3'] as k}
        <button type="button" onclick={() => pressKey(k)} class="h-11 rounded-[10px] bg-[#1C1C1E] text-base font-mono-num text-white hover:bg-[#262629]">{k}</button>
      {/each}
      <button
        type="button"
        onclick={applyAndClose}
        class="row-span-2 rounded-[10px] bg-[var(--accent-tint)] border border-[var(--accent)]/60 text-base font-semibold text-[var(--accent)] hover:brightness-110"
      >
        =
      </button>

      <button type="button" onclick={() => pressKey('0')} class="col-span-2 h-11 rounded-[10px] bg-[#1C1C1E] text-base font-mono-num text-white hover:bg-[#262629]">0</button>
      <button type="button" onclick={() => pressKey(',')} class="h-11 rounded-[10px] bg-[#1C1C1E] text-base font-mono-num text-white hover:bg-[#262629]">,</button>
    </div>
  </div>
</div>
