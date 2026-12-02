<script lang="ts">
  import { workspace } from '$lib/application/stores.svelte';

  function formatTime(totalMinutes: number): string {
    const h = Math.floor(totalMinutes / 60).toString().padStart(2, '0');
    const m = (totalMinutes % 60).toString().padStart(2, '0');
    return `${h}:${m}`;
  }
</script>

<section class="rounded-xl border border-slate-800 bg-slate-900/50 p-4">
  <h2 class="mb-3 text-sm font-semibold uppercase tracking-wider text-slate-300">
    Часова сітка дня (Time Blocking)
  </h2>

  {#if workspace.slots.length === 0}
    <p class="text-sm text-slate-400">
      Натисніть «Сформувати розклад», щоб CSP-планувальник розподілив слоти.
    </p>
  {:else}
    <div class="space-y-2">
      {#each workspace.slots as slot (slot.id)}
        <div class="flex items-center justify-between rounded-lg border border-slate-800 bg-slate-950/70 px-3 py-2">
          <div>
            <span class="font-mono text-xs text-indigo-300">
              {formatTime(slot.startMinute)}–{formatTime(slot.endMinute)}
            </span>
            <p class="text-sm text-slate-100">{slot.title}</p>
          </div>
          <span class="text-xs text-slate-400">
            {slot.isHard ? 'Фіксовано' : `+${slot.bufferAfterMinutes} хв буфер`}
          </span>
        </div>
      {/each}
    </div>
  {/if}
</section>
