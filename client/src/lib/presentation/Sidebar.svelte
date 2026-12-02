<script lang="ts">
  import type { ActiveView } from '$lib/domain/types';
  import { workspace } from '$lib/application/stores.svelte';

  const navItems: Array<{ id: ActiveView; label: string }> = [
    { id: 'today', label: 'План на день' },
    { id: 'tasks', label: 'Реєстр завдань' },
    { id: 'goals', label: 'Цілі та soul.md' },
    { id: 'notes', label: 'Нотатки й граф' },
    { id: 'finance', label: 'Фінанси' },
    { id: 'backlog', label: 'Backlog (відсіяне)' },
  ];
</script>

<aside class="w-60 shrink-0 border-r border-slate-800 bg-slate-900/70 p-4 flex flex-col justify-between">
  <div>
    <div class="mb-6 flex items-center justify-between">
      <span class="text-lg font-semibold tracking-tight text-slate-100">InTime</span>
      <span class="rounded bg-emerald-500/15 px-2 py-0.5 text-xs text-emerald-300">Local-First</span>
    </div>

    <nav class="space-y-1">
      {#each navItems as item}
        <button
          type="button"
          onclick={() => (workspace.activeView = item.id)}
          class="w-full rounded-lg px-3 py-2 text-left text-sm transition {workspace.activeView === item.id
            ? 'bg-indigo-600 text-white'
            : 'text-slate-300 hover:bg-slate-800'}"
        >
          {item.label}
        </button>
      {/each}
    </nav>
  </div>

  <button
    type="button"
    onclick={() => workspace.runAutoSchedule()}
    class="w-full rounded-lg bg-indigo-500 px-3 py-2 text-sm font-medium text-white hover:bg-indigo-400"
  >
    Сформувати розклад
  </button>
</aside>
