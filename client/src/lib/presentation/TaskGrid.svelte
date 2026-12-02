<script lang="ts">
  import { workspace } from '$lib/application/stores.svelte';
</script>

<section class="rounded-xl border border-slate-800 bg-slate-900/50 p-4">
  <div class="mb-3 flex items-center justify-between">
    <h2 class="text-sm font-semibold uppercase tracking-wider text-slate-300">
      Динамічна сітка завдань
    </h2>
    <span class="text-xs text-slate-400">{workspace.activeTasks.length} активних</span>
  </div>

  {#if workspace.activeTasks.length === 0}
    <p class="text-sm text-slate-400">
      Завдань поки немає. Додайте перше завдання або синхронізуйте локальну базу SQLite.
    </p>
  {:else}
    <div class="space-y-2">
      {#each workspace.activeTasks as task (task.id)}
        <div class="flex items-center justify-between rounded-lg border border-slate-800 bg-slate-950/60 px-3 py-2">
          <div>
            <p class="text-sm font-medium text-slate-100">{task.title}</p>
            <p class="text-xs text-slate-400">
              {task.category} · прогноз {task.adjustedMinutes} хв · S_sem {(task.semanticScore * 100).toFixed(0)}%
            </p>
          </div>
          <span class="rounded bg-indigo-500/20 px-2 py-1 text-xs font-mono text-indigo-300">
            W = {task.weightW.toFixed(2)}
          </span>
        </div>
      {/each}
    </div>
  {/if}
</section>
