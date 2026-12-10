<script lang="ts">
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';

  interface Props {
    src: string;
    title: string;
    onClose: () => void;
    onDelete?: () => void;
  }

  let { src, title, onClose, onDelete }: Props = $props();

  let scale = $state(1);
  let tx = $state(0);
  let ty = $state(0);
  let rotation = $state(0);
  let menuOpen = $state(false);

  const activePointers = new Map<number, { x: number; y: number }>();
  let pinchBaseDist = 0;
  let pinchBaseScale = 1;
  let panLastX = 0;
  let panLastY = 0;
  let lastTapAt = 0;

  function clampScale(next: number): number {
    return Math.min(6, Math.max(0.5, next));
  }

  function resetTransform() {
    scale = 1;
    tx = 0;
    ty = 0;
    rotation = 0;
  }

  function handleWheel(e: WheelEvent) {
    e.preventDefault();
    if (e.shiftKey) {
      tx -= e.deltaY * 0.6;
      return;
    }
    const factor = e.deltaY < 0 ? 1.14 : 0.88;
    const next = clampScale(scale * factor);
    scale = next;
    if (next <= 1.01 && Math.abs(e.deltaY) > 0 && next < scale) {
      tx = 0;
      ty = 0;
    }
  }

  function pointerDistance(): number {
    const pts = [...activePointers.values()];
    if (pts.length < 2) return 0;
    return Math.hypot(pts[1].x - pts[0].x, pts[1].y - pts[0].y);
  }

  function handlePointerDown(e: PointerEvent) {
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    activePointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (activePointers.size === 1) {
      panLastX = e.clientX;
      panLastY = e.clientY;
    } else if (activePointers.size === 2) {
      pinchBaseDist = pointerDistance();
      pinchBaseScale = scale;
      const now = performance.now();
      if (now - lastTapAt < 340) {
        resetTransform();
      }
      lastTapAt = now;
    }
  }

  function handlePointerMove(e: PointerEvent) {
    if (!activePointers.has(e.pointerId)) return;
    activePointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (activePointers.size === 1) {
      const dx = e.clientX - panLastX;
      const dy = e.clientY - panLastY;
      panLastX = e.clientX;
      panLastY = e.clientY;
      tx += dx;
      ty += dy;
    } else if (activePointers.size >= 2 && pinchBaseDist > 0) {
      const dist = pointerDistance();
      scale = clampScale((dist / pinchBaseDist) * pinchBaseScale);
    }
  }

  function handlePointerUp(e: PointerEvent) {
    activePointers.delete(e.pointerId);
    if (activePointers.size === 1) {
      const remaining = [...activePointers.values()][0];
      panLastX = remaining.x;
      panLastY = remaining.y;
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="fixed inset-0 z-[95] bg-black flex flex-col select-none overflow-hidden"
  onkeydown={(e) => {
    if (e.key === 'Escape') onClose();
  }}
>
  <!-- Top Overlay Controls -->
  <header class="absolute top-0 left-0 right-0 z-20 px-4 py-3 flex items-center justify-between gap-3 bg-gradient-to-b from-black/80 via-black/40 to-transparent">
    <div class="flex items-center gap-2.5 min-w-0">
      <button
        type="button"
        onclick={onClose}
        aria-label={i18n.t('nav.back')}
        class="h-9 w-9 rounded-full bg-black/60 border border-white/15 flex items-center justify-center text-white hover:border-[var(--accent)] shrink-0"
      >
        <UI_ICONS.ArrowLeft size={18} />
      </button>
      <span class="text-sm font-medium text-white truncate">{title}</span>
    </div>

    <div class="flex items-center gap-2 shrink-0 relative">
      <span class="text-xs font-mono-num text-[#9A9EA7] px-2 py-1 rounded-full bg-black/55 border border-white/10">
        {Math.round(scale * 100)}%
      </span>

      <button
        type="button"
        onclick={() => (menuOpen = !menuOpen)}
        aria-label={i18n.t('common.more')}
        class="h-9 w-9 rounded-full bg-black/60 border border-white/15 flex items-center justify-center text-white hover:border-[var(--accent)]"
      >
        <UI_ICONS.MoreVertical size={17} />
      </button>

      {#if menuOpen}
        <div class="absolute right-0 top-11 w-48 rounded-[14px] bg-[var(--surface-popover)] border border-[var(--border-default)] shadow-2xl p-1.5 flex flex-col gap-0.5 animate-modal-pop">
          <button
            type="button"
            onclick={() => {
              rotation = (rotation + 90) % 360;
              menuOpen = false;
            }}
            class="w-full px-3 py-2 rounded-[9px] text-left text-[13px] text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)] flex items-center gap-2"
          >
            <UI_ICONS.RotateCcw size={14} />
            <span>{i18n.t('editor.rotate')}</span>
          </button>
          <button
            type="button"
            onclick={() => {
              resetTransform();
              menuOpen = false;
            }}
            class="w-full px-3 py-2 rounded-[9px] text-left text-[13px] text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)] flex items-center gap-2"
          >
            <UI_ICONS.RefreshCw size={14} />
            <span>{i18n.t('editor.reset_zoom')}</span>
          </button>
          {#if onDelete}
            <button
              type="button"
              onclick={() => {
                menuOpen = false;
                onDelete?.();
                onClose();
              }}
              class="w-full px-3 py-2 rounded-[9px] text-left text-[13px] text-[var(--status-error)] hover:bg-[var(--status-error-tint)] flex items-center gap-2"
            >
              <UI_ICONS.Trash2 size={14} />
              <span>{i18n.t('object.trash')}</span>
            </button>
          {/if}
        </div>
      {/if}
    </div>
  </header>

  <!-- Zoom / Pan Interactive Canvas -->
  <div
    class="flex-1 w-full h-full flex items-center justify-center touch-none cursor-grab active:cursor-grabbing"
    onwheel={handleWheel}
    onpointerdown={handlePointerDown}
    onpointermove={handlePointerMove}
    onpointerup={handlePointerUp}
    onpointercancel={handlePointerUp}
    ondblclick={resetTransform}
  >
    <img
      {src}
      alt={title}
      draggable="false"
      class="max-w-full max-h-full object-contain pointer-events-none select-none will-change-transform"
      style="transform: translate3d({tx}px, {ty}px, 0) scale({scale}) rotate({rotation}deg);"
    />
  </div>
</div>
