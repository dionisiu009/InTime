<script lang="ts">
  // Контейнер для WebGL-полотна Pixi.js (до 2000 вершин / 5000 ребер при 60 FPS)
  let canvasHost: HTMLDivElement | undefined = $state();
</script>

<section class="rounded-xl border border-slate-800 bg-slate-900/50 p-4 flex flex-col gap-3">
  <div class="flex items-center justify-between">
    <h2 class="text-sm font-semibold uppercase tracking-wider text-slate-300">
      2D-граф знань (Pixi.js WebGL)
    </h2>
    <span class="text-xs text-slate-400">petgraph</span>
  </div>
  <div
    bind:this={canvasHost}
    class="h-64 w-full rounded-lg border border-dashed border-slate-700 bg-slate-950/80 flex items-center justify-center text-xs text-slate-500"
  >
    Область рендерингу графа цілей, нотаток Tiptap та завдань
  </div>
</section>
