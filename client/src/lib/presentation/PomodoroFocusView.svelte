<script lang="ts">
  import { workspace } from '$lib/application/stores.svelte';

  function formatTimer(seconds: number): string {
    const m = Math.floor(seconds / 60).toString().padStart(2, '0');
    const s = (seconds % 60).toString().padStart(2, '0');
    return `${m}:${s}`;
  }
</script>

<section class="rounded-xl border border-slate-800 bg-slate-900/60 p-4 flex items-center justify-between">
  <div>
    <p class="text-xs uppercase tracking-wider text-slate-400">Таймер Pomodoro</p>
    <p class="text-sm font-medium text-slate-100">{workspace.pomodoro.activeTaskTitle}</p>
  </div>
  <div class="flex items-center gap-3">
    <span class="font-mono text-2xl font-semibold text-emerald-300">
      {formatTimer(workspace.pomodoro.remainingSeconds)}
    </span>
    <button
      type="button"
      onclick={() => (workspace.focusMode = !workspace.focusMode)}
      class="rounded-lg border border-slate-700 px-3 py-1.5 text-xs text-slate-200 hover:bg-slate-800"
    >
      {workspace.focusMode ? 'Вийти з фокусу' : 'Режим фокусу'}
    </button>
  </div>
</section>
