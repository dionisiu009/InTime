<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { Application, Graphics } from 'pixi.js';
  import type { CspBenchmarkRowDto, SqliteBenchmarkRowDto } from '$lib/domain/types';
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import { ipc, isTauriRuntime } from '$lib/infrastructure/ipc';

  type WebGlPreset = 'small' | 'medium' | 'stress';

  const PRESETS: Record<WebGlPreset, { nodes: number; edges: number; label: string }> = {
    small: { nodes: 100, edges: 250, label: '100 / 250' },
    medium: { nodes: 500, edges: 1250, label: '500 / 1250' },
    stress: { nodes: 2000, edges: 5000, label: '2000 / 5000' },
  };

  let runningBackend = $state(false);
  let cspRows = $state<CspBenchmarkRowDto[]>([]);
  let sqliteRows = $state<SqliteBenchmarkRowDto[]>([]);

  let webglPreset = $state<WebGlPreset>('stress');
  let runningWebgl = $state(false);
  let webglCanvasEl: HTMLCanvasElement | undefined = $state();
  let webglMetrics = $state<{
    nodes: number;
    edges: number;
    avgFps: number;
    minFps: number;
    p95FrameMs: number;
    samples: number[];
    passed: boolean;
  } | null>(null);

  let activeApp: Application | null = null;
  let benchRaf: number | null = null;

  async function runBackendBenchmarks(): Promise<void> {
    if (!isTauriRuntime() || runningBackend) return;
    runningBackend = true;
    try {
      const res = await ipc.runNfrBenchmarks();
      cspRows = res.cspRows;
      sqliteRows = res.sqliteRows;
    } finally {
      runningBackend = false;
    }
  }

  function stopWebglBench(): void {
    if (benchRaf !== null) {
      cancelAnimationFrame(benchRaf);
      benchRaf = null;
    }
    if (activeApp) {
      activeApp.destroy(false, { children: true, texture: true, textureSource: true });
      activeApp = null;
    }
    runningWebgl = false;
  }

  async function runWebglBenchmark(): Promise<void> {
    if (!webglCanvasEl || runningWebgl) return;
    stopWebglBench();
    runningWebgl = true;

    const { nodes: nCount, edges: eCount } = PRESETS[webglPreset];
    const w = Math.max(320, webglCanvasEl.clientWidth || 640);
    const h = 210;

    const app = new Application();
    try {
      await app.init({
        canvas: webglCanvasEl,
        width: w,
        height: h,
        background: 0x050507,
        antialias: true,
        resolution: Math.min(window.devicePixelRatio || 1, 2),
        autoDensity: true,
        preference: ['webgl', 'canvas'],
      });
    } catch {
      runningWebgl = false;
      return;
    }

    activeApp = app;
    const gfx = new Graphics();
    app.stage.addChild(gfx);

    const palette = [0xff7a00, 0x4b8bff, 0x6bd968, 0xa78bfa, 0xf5b731, 0x38bdf8];
    const pts = Array.from({ length: nCount }, (_, i) => ({
      x: (Math.sin(i * 1.7) * 0.42 + 0.5) * w,
      y: (Math.cos(i * 2.3) * 0.42 + 0.5) * h,
      vx: Math.cos(i) * 0.45,
      vy: Math.sin(i) * 0.45,
      col: palette[i % palette.length],
    }));
    const edges = Array.from({ length: eCount }, (_, i) => ({
      a: i % nCount,
      b: (i * 7 + 13) % nCount,
    }));

    const frameDurations: number[] = [];
    const fpsSeries: number[] = [];
    let lastTs = performance.now();
    let bucketStart = lastTs;
    let bucketFrames = 0;
    const benchStart = lastTs;
    const DURATION_MS = 2600;

    const tick = (now: number) => {
      const dt = now - lastTs;
      lastTs = now;
      if (dt > 0 && dt < 500) {
        frameDurations.push(dt);
      }
      bucketFrames += 1;
      if (now - bucketStart >= 220) {
        const curFps = (bucketFrames * 1000) / (now - bucketStart);
        fpsSeries.push(Math.round(curFps));
        bucketFrames = 0;
        bucketStart = now;
      }

      gfx.clear();
      for (let i = 0; i < edges.length; i++) {
        const e = edges[i];
        const pa = pts[e.a];
        const pb = pts[e.b];
        gfx.moveTo(pa.x, pa.y).lineTo(pb.x, pb.y).stroke({ width: 0.7, color: 0x3f3f46, alpha: 0.25 });
      }
      for (let i = 0; i < pts.length; i++) {
        const p = pts[i];
        p.x += p.vx;
        p.y += p.vy;
        if (p.x < 8 || p.x > w - 8) p.vx *= -1;
        if (p.y < 8 || p.y > h - 8) p.vy *= -1;
        gfx.circle(p.x, p.y, i % 50 === 0 ? 5.5 : 2.3).fill({ color: p.col, alpha: 0.9 });
      }

      if (now - benchStart < DURATION_MS) {
        benchRaf = requestAnimationFrame(tick);
      } else {
        const sorted = [...frameDurations].sort((a, b) => a - b);
        const avgMs = sorted.reduce((s, v) => s + v, 0) / Math.max(1, sorted.length);
        const p95Ms = sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * 0.95))] ?? avgMs;
        const avgFps = Math.round((1000 / Math.max(1, avgMs)) * 10) / 10;
        const minFps =
          fpsSeries.length > 0 ? Math.min(...fpsSeries) : Math.round((1000 / p95Ms) * 10) / 10;
        webglMetrics = {
          nodes: nCount,
          edges: eCount,
          avgFps,
          minFps,
          p95FrameMs: Math.round(p95Ms * 100) / 100,
          samples: fpsSeries,
          passed: avgFps >= 58,
        };
        stopWebglBench();
      }
    };

    benchRaf = requestAnimationFrame(tick);
  }

  async function runAllBenchmarks(): Promise<void> {
    await runBackendBenchmarks();
    await runWebglBenchmark();
  }

  onMount(() => {
    void runAllBenchmarks();
  });

  onDestroy(() => {
    stopWebglBench();
  });
</script>

<div class="w-full max-w-5xl mx-auto py-3 px-1 flex flex-col gap-5">
  <!-- Header Banner -->
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div>
      <h1 class="font-headline text-xl font-semibold text-[var(--text-primary)]">
        {i18n.t('tests.title')}
      </h1>
      <p class="text-xs text-[var(--text-secondary)] mt-0.5">
        {i18n.t('tests.subtitle')}
      </p>
    </div>

    <button
      type="button"
      disabled={runningBackend || runningWebgl}
      onclick={() => void runAllBenchmarks()}
      class="inline-flex items-center gap-2 rounded-[12px] bg-[var(--accent)] text-[var(--on-accent)] px-4 py-2 text-xs font-semibold hover:brightness-110 disabled:opacity-50 transition-all"
    >
      <UI_ICONS.Play size={14} />
      <span>{runningBackend || runningWebgl ? i18n.t('tests.running') : i18n.t('tests.run_all')}</span>
    </button>
  </div>

  <!-- 1. Energy-CSP Scheduler Benchmark -->
  <section class="rounded-[16px] bg-[#0D0D10] border border-[var(--border-default)] p-4 flex flex-col gap-3">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <h2 class="text-sm font-semibold text-[var(--text-primary)]">{i18n.t('tests.csp_title')}</h2>
      <span class="text-[11px] font-mono-num text-[#38BDF8] bg-[#0F2633] px-2.5 py-0.5 rounded-full">
        {i18n.t('tests.csp_target')}
      </span>
    </div>

    <div class="overflow-x-auto">
      <table class="w-full text-left text-xs border-collapse">
        <thead>
          <tr class="border-b border-[#222228] text-[var(--text-secondary)] text-[11px]">
            <th class="py-2 pr-3">{i18n.t('tests.tasks_col')}</th>
            <th class="py-2 pr-3">{i18n.t('tests.horizon_col')}</th>
            <th class="py-2 pr-3">{i18n.t('tests.elapsed_ms')}</th>
            <th class="py-2 pr-3">{i18n.t('tests.hard_collisions')}</th>
            <th class="py-2 pr-3">{i18n.t('tests.fragmentation')}</th>
            <th class="py-2 pr-3">{i18n.t('tests.min_day_e')}</th>
            <th class="py-2 pr-3">{i18n.t('tests.min_eve_e')}</th>
            <th class="py-2 pr-3">{i18n.t('tests.placed_lotus')}</th>
            <th class="py-2 text-right">{i18n.t('tests.status_col')}</th>
          </tr>
        </thead>
        <tbody class="font-mono-num">
          {#each cspRows as row}
            <tr class="border-b border-[#18181D] last:border-b-0">
              <td class="py-2.5 pr-3 text-[var(--text-primary)] font-semibold">{row.taskCount}</td>
              <td class="py-2.5 pr-3 text-[var(--text-secondary)]">{row.horizonDays}d</td>
              <td class="py-2.5 pr-3 text-[#38BDF8] font-semibold">{row.elapsedMs.toFixed(2)} ms</td>
              <td class="py-2.5 pr-3 text-[#6BD968]">{row.hardCollisions}</td>
              <td class="py-2.5 pr-3 text-[var(--text-secondary)]">{row.fragmentationPct.toFixed(1)}%</td>
              <td class="py-2.5 pr-3 text-[var(--text-primary)]">{row.minDayEnergy}</td>
              <td class="py-2.5 pr-3 text-[var(--text-primary)]">{row.minEveningEnergy}</td>
              <td class="py-2.5 pr-3 text-[var(--text-secondary)]">{row.placedCount} ({row.lotusCount})</td>
              <td class="py-2.5 text-right">
                <span
                  class="inline-block rounded-full px-2 py-0.5 text-[10.5px] font-semibold {row.passed
                    ? 'bg-[#182A16] text-[#6BD968]'
                    : 'bg-[#2D1414] text-[#EF4444]'}"
                >
                  {row.passed ? i18n.t('tests.pass') : i18n.t('tests.fail')}
                </span>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>

  <!-- 2. SQLite WAL + FTS5 Benchmark -->
  <section class="rounded-[16px] bg-[#0D0D10] border border-[var(--border-default)] p-4 flex flex-col gap-3">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <h2 class="text-sm font-semibold text-[var(--text-primary)]">{i18n.t('tests.sqlite_title')}</h2>
      <span class="text-[11px] font-mono-num text-[#6BD968] bg-[#182A16] px-2.5 py-0.5 rounded-full">
        {i18n.t('tests.sqlite_target')}
      </span>
    </div>

    <div class="overflow-x-auto">
      <table class="w-full text-left text-xs border-collapse">
        <thead>
          <tr class="border-b border-[#222228] text-[var(--text-secondary)] text-[11px]">
            <th class="py-2 pr-3">{i18n.t('tests.operation')}</th>
            <th class="py-2 pr-3">{i18n.t('tests.iterations')}</th>
            <th class="py-2 pr-3">{i18n.t('tests.avg_ms')}</th>
            <th class="py-2 pr-3">{i18n.t('tests.p50_ms')}</th>
            <th class="py-2 pr-3">{i18n.t('tests.p95_ms')}</th>
            <th class="py-2 pr-3">{i18n.t('tests.p99_ms')}</th>
            <th class="py-2 pr-3">{i18n.t('tests.ops_sec')}</th>
            <th class="py-2 text-right">{i18n.t('tests.status_col')}</th>
          </tr>
        </thead>
        <tbody class="font-mono-num">
          {#each sqliteRows as row}
            <tr class="border-b border-[#18181D] last:border-b-0">
              <td class="py-2.5 pr-3 font-sans text-[var(--text-primary)]">{row.operation}</td>
              <td class="py-2.5 pr-3 text-[var(--text-secondary)]">{row.iterations}</td>
              <td class="py-2.5 pr-3 text-[var(--text-primary)]">{row.avgMs.toFixed(3)}</td>
              <td class="py-2.5 pr-3 text-[var(--text-secondary)]">{row.p50Ms.toFixed(3)}</td>
              <td class="py-2.5 pr-3 text-[var(--text-secondary)]">{row.p95Ms.toFixed(3)}</td>
              <td class="py-2.5 pr-3 text-[#6BD968] font-semibold">{row.p99Ms.toFixed(3)}</td>
              <td class="py-2.5 pr-3 text-[var(--accent)]">{Math.round(row.opsPerSec)}</td>
              <td class="py-2.5 text-right">
                <span
                  class="inline-block rounded-full px-2 py-0.5 text-[10.5px] font-semibold {row.passed
                    ? 'bg-[#182A16] text-[#6BD968]'
                    : 'bg-[#2D1414] text-[#EF4444]'}"
                >
                  {row.passed ? i18n.t('tests.pass') : i18n.t('tests.fail')}
                </span>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>

  <!-- 3. Live Pixi.js WebGL Graph FPS Benchmark -->
  <section class="rounded-[16px] bg-[#0D0D10] border border-[var(--border-default)] p-4 flex flex-col gap-3">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <h2 class="text-sm font-semibold text-[var(--text-primary)]">{i18n.t('tests.webgl_title')}</h2>
      <span class="text-[11px] font-mono-num text-[#A78BFA] bg-[#231830] px-2.5 py-0.5 rounded-full">
        {i18n.t('tests.webgl_target')}
      </span>
    </div>

    <div class="flex flex-wrap items-center justify-between gap-2">
      <div class="flex items-center gap-1.5">
        <span class="text-xs text-[var(--text-secondary)] mr-1">{i18n.t('tests.nodes_preset')}:</span>
        {#each (['small', 'medium', 'stress'] as const) as key}
          <button
            type="button"
            onclick={() => {
              webglPreset = key;
              void runWebglBenchmark();
            }}
            class="rounded-[9px] px-2.5 py-1 text-xs font-mono-num border transition-colors {webglPreset === key
              ? 'border-[var(--accent)] bg-[var(--accent-tint)] text-[var(--accent)]'
              : 'border-[var(--border-default)] bg-[#141418] text-[var(--text-secondary)] hover:text-white'}"
          >
            {PRESETS[key].label}
          </button>
        {/each}
      </div>

      <button
        type="button"
        disabled={runningWebgl}
        onclick={() => void runWebglBenchmark()}
        class="inline-flex items-center gap-1.5 rounded-[10px] bg-[#16161B] border border-[var(--border-default)] hover:border-[var(--accent)] px-3 py-1.5 text-xs text-[var(--text-primary)] disabled:opacity-45"
      >
        <UI_ICONS.RotateCw size={13} class="text-[var(--accent)]" />
        <span>{runningWebgl ? i18n.t('tests.running') : i18n.t('tests.run_webgl')}</span>
      </button>
    </div>

    <div class="grid grid-cols-1 lg:grid-cols-3 gap-3 items-stretch">
      <div class="lg:col-span-2 rounded-[12px] overflow-hidden border border-[#222228] bg-[#050507] h-[210px]">
        <canvas bind:this={webglCanvasEl} class="w-full h-full block"></canvas>
      </div>

      <div class="rounded-[12px] bg-[#09090B] border border-[#222228] p-3 flex flex-col justify-between gap-3">
        {#if webglMetrics}
          <div class="grid grid-cols-2 gap-2.5 font-mono-num">
            <div>
              <span class="block text-[10px] text-[var(--text-secondary)] uppercase">{i18n.t('tests.avg_fps')}</span>
              <span class="text-lg font-bold text-[#6BD968]">{webglMetrics.avgFps}</span>
            </div>
            <div>
              <span class="block text-[10px] text-[var(--text-secondary)] uppercase">{i18n.t('tests.min_fps')}</span>
              <span class="text-lg font-bold text-[var(--text-primary)]">{webglMetrics.minFps}</span>
            </div>
            <div>
              <span class="block text-[10px] text-[var(--text-secondary)] uppercase">{i18n.t('tests.p95_frame')}</span>
              <span class="text-sm font-semibold text-[#38BDF8]">{webglMetrics.p95FrameMs} ms</span>
            </div>
            <div>
              <span class="block text-[10px] text-[var(--text-secondary)] uppercase">{i18n.t('tests.status_col')}</span>
              <span
                class="inline-block mt-0.5 rounded-full px-2 py-0.5 text-[10.5px] font-semibold {webglMetrics.passed
                  ? 'bg-[#182A16] text-[#6BD968]'
                  : 'bg-[#2D1414] text-[#EF4444]'}"
              >
                {webglMetrics.passed ? i18n.t('tests.pass') : i18n.t('tests.fail')}
              </span>
            </div>
          </div>

          {#if webglMetrics.samples.length > 1}
            {@const pts = webglMetrics.samples
              .map((fps, idx) => {
                const x = (idx / Math.max(1, webglMetrics!.samples.length - 1)) * 200;
                const y = 44 - Math.min(40, (fps / 120) * 40);
                return `${x.toFixed(1)},${y.toFixed(1)}`;
              })
              .join(' ')}
            <svg viewBox="0 0 200 46" class="w-full h-11 overflow-visible">
              <line x1="0" y1="24" x2="200" y2="24" stroke="#27272A" stroke-dasharray="3 3" stroke-width="1" />
              <polyline fill="none" stroke="#A78BFA" stroke-width="1.8" points={pts} />
            </svg>
          {/if}
        {:else}
          <div class="h-full flex items-center justify-center text-xs text-[var(--text-secondary)]">
            {i18n.t('tests.running')}
          </div>
        {/if}
      </div>
    </div>
  </section>
</div>
