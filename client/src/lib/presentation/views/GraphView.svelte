<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { Application, Container, Graphics } from 'pixi.js';
  import { appStore } from '$lib/application/appStore.svelte';
  import { graphSettingsStore } from '$lib/application/graphSettingsStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import {
    GraphSimulation,
    type GraphNode,
  } from '$lib/domain/graphLayout';
  import type { ObjectRelationEdgeDto } from '$lib/domain/types';
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import { ipc, isTauriRuntime } from '$lib/infrastructure/ipc';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';

  let containerEl: HTMLDivElement | undefined = $state();
  let canvasEl: HTMLCanvasElement | undefined = $state();

  let relations = $state<ObjectRelationEdgeDto[]>([]);
  let isEmptyGraph = $state(false);
  let stats = $state({ projects: 0, objects: 0, edges: 0 });
  let hoveredSummary = $state<{
    id: string;
    title: string;
    color: string;
    kind: 'project' | 'object';
    projectTitle: string;
  } | null>(null);

  // Synced DOM overlay descriptor list (updated only when graph structure changes, NOT every frame)
  let overlayNodes = $state<
    {
      id: string;
      kind: 'project' | 'object';
      title: string;
      icon: string | null;
      color: string;
    }[]
  >([]);

  const projectBadgeEls = new Map<string, HTMLDivElement>();
  const labelEls = new Map<string, HTMLDivElement>();

  function bindProjectBadge(el: HTMLDivElement, id: string) {
    projectBadgeEls.set(id, el);
    return {
      destroy() {
        projectBadgeEls.delete(id);
      },
    };
  }

  function bindNodeLabel(el: HTMLDivElement, id: string) {
    labelEls.set(id, el);
    return {
      destroy() {
        labelEls.delete(id);
      },
    };
  }

  // Mutable simulation & camera state (kept outside Svelte $state for 60 FPS zero-proxy physics)
  const sim = new GraphSimulation();
  let camX = 0;
  let camY = 0;
  let camZoom = 1;
  let viewWidth = 800;
  let viewHeight = 600;
  let centeredOnce = false;

  let pixiApp: Application | null = null;
  let worldContainer: Container | null = null;
  let edgeGfx: Graphics | null = null;
  let nodeGfx: Graphics | null = null;
  let fallbackCtx: CanvasRenderingContext2D | null = null;

  let rafId: number | null = null;
  let dirtyDraw = true;
  let hoveredNodeId: string | null = null;
  let draggedNode: GraphNode | null = null;
  let draggingMoved = false;
  let pointerDownPos = { x: 0, y: 0 };
  let panStartCam = { x: 0, y: 0 };
  let isPanning = false;
  const activePointers = new Map<number, { x: number; y: number }>();
  let pinchStartDist = 0;
  let pinchStartZoom = 1;

  let lastFitNonce = graphSettingsStore.fitNonce;
  let lastRestartNonce = graphSettingsStore.restartNonce;

  const projectTitleMap = $derived.by(() => {
    const map = new Map<string, string>();
    map.set('inbox', i18n.t('graph.inbox_label'));
    for (const p of workspaceStore.projects) {
      map.set(p.id, p.title);
    }
    return map;
  });

  function hubScreenRadius(zoom: number): number {
    return Math.max(13, Math.min(25, 18.5 * Math.pow(Math.max(0.15, zoom), 0.45)));
  }

  function screenToWorld(sx: number, sy: number): { x: number; y: number } {
    return {
      x: (sx - camX) / camZoom,
      y: (sy - camY) / camZoom,
    };
  }

  function fitToScreen(): void {
    if (viewWidth <= 0 || viewHeight <= 0) return;
    const bounds = sim.computeBounds();
    if (!bounds) {
      camX = viewWidth / 2;
      camY = viewHeight / 2;
      camZoom = 1;
      dirtyDraw = true;
      return;
    }
    const spanX = Math.max(120, bounds.maxX - bounds.minX);
    const spanY = Math.max(120, bounds.maxY - bounds.minY);
    const padFactor = appStore.isDesktop ? 0.74 : 0.78;
    const zoomX = (viewWidth * padFactor) / spanX;
    const zoomY = (viewHeight * padFactor) / spanY;
    camZoom = Math.max(0.24, Math.min(1.8, Math.min(zoomX, zoomY)));
    const midX = (bounds.minX + bounds.maxX) * 0.5;
    const midY = (bounds.minY + bounds.maxY) * 0.5;
    camX = viewWidth * 0.5 - midX * camZoom;
    camY = viewHeight * 0.5 - midY * camZoom;
    dirtyDraw = true;
  }

  function zoomBy(factor: number, anchorX = viewWidth * 0.5, anchorY = viewHeight * 0.5): void {
    const nextZoom = Math.max(0.16, Math.min(4.5, camZoom * factor));
    const ratio = nextZoom / camZoom;
    camX = anchorX - (anchorX - camX) * ratio;
    camY = anchorY - (anchorY - camY) * ratio;
    camZoom = nextZoom;
    dirtyDraw = true;
  }

  async function loadRelations(): Promise<void> {
    if (!isTauriRuntime()) {
      relations = [];
      return;
    }
    try {
      relations = await ipc.listAllObjectRelations();
    } catch {
      relations = [];
    }
  }

  function rebuildGraph(preservePositions = true): void {
    sim.rebuild(
      {
        projects: workspaceStore.projects,
        objects: workspaceStore.allObjects,
        relations,
        inboxLabel: i18n.t('graph.inbox_label'),
        showInbox: graphSettingsStore.showInbox,
        showCompleted: graphSettingsStore.showCompleted,
        showProjectLinks: graphSettingsStore.showProjectLinks,
        showSubprojectLinks: graphSettingsStore.showSubprojectLinks,
        showObjectLinks: graphSettingsStore.showObjectLinks,
      },
      preservePositions,
    );

    isEmptyGraph = sim.nodes.length === 0;
    stats = {
      projects: sim.projectCount,
      objects: sim.objectCount,
      edges: sim.edges.length,
    };

    overlayNodes = sim.nodes.map((n) => ({
      id: n.id,
      kind: n.kind,
      title: n.title,
      icon: n.icon ?? null,
      color: n.color,
    }));

    if (!centeredOnce && sim.nodes.length > 0) {
      centeredOnce = true;
      // Warm up physics briefly so initial frame looks balanced, then fit to view
      for (let i = 0; i < 42; i++) {
        sim.step({
          repulsion: graphSettingsStore.repulsion,
          linkDistance: graphSettingsStore.linkDistance,
          centerGravity: graphSettingsStore.centerGravity,
        });
      }
      fitToScreen();
    }

    dirtyDraw = true;
  }

  function computeSearchMatchIds(): Set<string> | null {
    const q = graphSettingsStore.searchQuery.trim().toLowerCase();
    if (!q) return null;
    const matched = new Set<string>();
    for (const n of sim.nodes) {
      if (n.title.toLowerCase().includes(q)) {
        matched.add(n.id);
      }
    }
    return matched;
  }

  function drawScene(): void {
    const matchedIds = computeSearchMatchIds();
    const activeId = hoveredNodeId;
    const activeNeighbors = activeId ? sim.adjacency.get(activeId) ?? null : null;
    const hasHighlight = Boolean(activeId || matchedIds);

    const isNodeHighlighted = (id: string): boolean => {
      if (activeId) {
        return id === activeId || (activeNeighbors ? activeNeighbors.has(id) : false);
      }
      if (matchedIds) {
        return matchedIds.has(id);
      }
      return true;
    };

    const isEdgeHighlighted = (source: string, target: string): boolean => {
      if (activeId) {
        return source === activeId || target === activeId;
      }
      if (matchedIds) {
        return matchedIds.has(source) || matchedIds.has(target);
      }
      return true;
    };

    const baseEdgeAlpha = graphSettingsStore.edgeOpacity;
    const dotBaseSize = graphSettingsStore.nodeSize;
    const invScale = 1 / Math.max(0.35, Math.min(2.2, camZoom));
    const projWorldRadius = hubScreenRadius(camZoom) / camZoom;
    const dotWorldBoost = camZoom < 0.48 ? Math.pow(0.48 / camZoom, 0.55) : 1;

    if (worldContainer && edgeGfx && nodeGfx) {
      worldContainer.position.set(camX, camY);
      worldContainer.scale.set(camZoom);

      edgeGfx.clear();
      const edges = sim.edges;
      const nodes = sim.nodes;

      for (let i = 0; i < edges.length; i++) {
        const e = edges[i];
        const a = nodes[e.sourceIdx];
        const b = nodes[e.targetIdx];
        const lit = isEdgeHighlighted(e.source, e.target);

        let width = 1.0 * invScale;
        let alpha = baseEdgeAlpha;

        if (e.kind === 'subproject') {
          width = (lit && hasHighlight ? 2.2 : 1.35) * invScale;
          alpha = lit
            ? hasHighlight
              ? 0.9
              : Math.min(0.68, baseEdgeAlpha + 0.14)
            : 0.07;
        } else if (e.kind === 'object_relation') {
          width = (lit && hasHighlight ? 2.0 : e.crossProject ? 1.3 : 1.1) * invScale;
          alpha = lit
            ? hasHighlight
              ? 0.92
              : Math.min(0.84, baseEdgeAlpha + (e.crossProject ? 0.24 : 0.14))
            : 0.065;
        } else {
          // project_object
          width = (lit && hasHighlight ? 1.55 : 0.9) * invScale;
          alpha = lit
            ? hasHighlight
              ? 0.8
              : baseEdgeAlpha * 0.78
            : 0.055;
        }

        if (e.kind === 'object_relation' && e.crossProject) {
          const mx = (a.x + b.x) * 0.5;
          const my = (a.y + b.y) * 0.5;
          edgeGfx
            .moveTo(a.x, a.y)
            .lineTo(mx, my)
            .stroke({ width, color: e.sourceColorNum, alpha });
          edgeGfx
            .moveTo(mx, my)
            .lineTo(b.x, b.y)
            .stroke({ width, color: e.targetColorNum, alpha });
        } else {
          const col = e.kind === 'project_object' ? e.targetColorNum : e.sourceColorNum;
          edgeGfx
            .moveTo(a.x, a.y)
            .lineTo(b.x, b.y)
            .stroke({ width, color: col, alpha });
        }
      }

      nodeGfx.clear();

      // Draw object dots first, then project hubs on top
      for (let i = 0; i < nodes.length; i++) {
        const n = nodes[i];
        if (n.kind !== 'object') continue;
        const lit = isNodeHighlighted(n.id);
        const isPrimary = activeId === n.id || Boolean(matchedIds?.has(n.id));
        const degBoost = Math.min(2.6, Math.sqrt(n.degree) * 0.65);
        const r = (dotBaseSize + degBoost + (isPrimary ? 1.7 : 0)) * dotWorldBoost;

        if (isPrimary) {
          nodeGfx
            .circle(n.x, n.y, r + 4.2 * invScale)
            .stroke({ width: 1.6 * invScale, color: n.colorNum, alpha: 0.85 });
        }

        const fillAlpha = !lit ? 0.14 : n.completed ? 0.52 : 0.96;
        nodeGfx.circle(n.x, n.y, r).fill({ color: n.colorNum, alpha: fillAlpha });

        if (n.completed) {
          nodeGfx
            .circle(n.x, n.y, r)
            .stroke({ width: 1.1 * invScale, color: n.colorNum, alpha: lit ? 0.85 : 0.2 });
        }
      }

      for (let i = 0; i < nodes.length; i++) {
        const n = nodes[i];
        if (n.kind !== 'project') continue;
        const lit = isNodeHighlighted(n.id);
        const isPrimary = activeId === n.id || Boolean(matchedIds?.has(n.id));

        if (isPrimary) {
          nodeGfx
            .circle(n.x, n.y, projWorldRadius + 5.5 * invScale)
            .stroke({ width: 1.8 * invScale, color: n.colorNum, alpha: 0.78 });
        }

        nodeGfx
          .circle(n.x, n.y, projWorldRadius)
          .fill({ color: 0x0d0d0d, alpha: lit ? 0.96 : 0.45 })
          .stroke({
            width: (isPrimary ? 2.6 : 1.75) * invScale,
            color: n.colorNum,
            alpha: lit ? 0.96 : 0.25,
          });
      }
    } else if (fallbackCtx && canvasEl) {
      // Safe Canvas2D fallback if WebGL isn't available
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const ctx = fallbackCtx;
      ctx.save();
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.fillStyle = '#000000';
      ctx.fillRect(0, 0, viewWidth, viewHeight);
      ctx.translate(camX, camY);
      ctx.scale(camZoom, camZoom);

      for (const e of sim.edges) {
        const a = sim.nodes[e.sourceIdx];
        const b = sim.nodes[e.targetIdx];
        const lit = isEdgeHighlighted(e.source, e.target);
        ctx.lineWidth = (e.kind === 'object_relation' ? 1.2 : 0.9) * invScale;
        ctx.globalAlpha = lit ? (hasHighlight ? 0.8 : baseEdgeAlpha) : 0.08;
        ctx.strokeStyle = b.color;
        ctx.beginPath();
        ctx.moveTo(a.x, a.y);
        ctx.lineTo(b.x, b.y);
        ctx.stroke();
      }

      for (const n of sim.nodes) {
        const lit = isNodeHighlighted(n.id);
        ctx.globalAlpha = lit ? 0.95 : 0.18;
        if (n.kind === 'object') {
          const r = (dotBaseSize + Math.min(2.6, Math.sqrt(n.degree) * 0.65)) * dotWorldBoost;
          ctx.fillStyle = n.color;
          ctx.beginPath();
          ctx.arc(n.x, n.y, r, 0, Math.PI * 2);
          ctx.fill();
        } else {
          ctx.fillStyle = '#0d0d0d';
          ctx.strokeStyle = n.color;
          ctx.lineWidth = 1.8 * invScale;
          ctx.beginPath();
          ctx.arc(n.x, n.y, projWorldRadius, 0, Math.PI * 2);
          ctx.fill();
          ctx.stroke();
        }
      }
      ctx.restore();
    }

    updateScreenOverlays(matchedIds, activeId, activeNeighbors, hasHighlight);
  }

  function updateScreenOverlays(
    matchedIds: Set<string> | null,
    activeId: string | null,
    activeNeighbors: Set<string> | null,
    hasHighlight: boolean,
  ): void {
    const dotSize = graphSettingsStore.nodeSize;
    const showLabels = graphSettingsStore.showLabels;
    const fadeThreshold = graphSettingsStore.labelFadeThreshold;
    const hubRadiusPx = hubScreenRadius(camZoom);
    const iconScale = hubRadiusPx / 18.5;

    for (let i = 0; i < sim.nodes.length; i++) {
      const n = sim.nodes[i];
      const sx = n.x * camZoom + camX;
      const sy = n.y * camZoom + camY;
      const onScreen = sx > -120 && sx < viewWidth + 120 && sy > -80 && sy < viewHeight + 80;

      const isPrimary = activeId === n.id || Boolean(matchedIds?.has(n.id));
      const isLit = !hasHighlight
        ? true
        : activeId
          ? n.id === activeId || (activeNeighbors ? activeNeighbors.has(n.id) : false)
          : Boolean(matchedIds?.has(n.id));

      if (n.kind === 'project') {
        const badgeEl = projectBadgeEls.get(n.id);
        if (badgeEl) {
          if (!onScreen) {
            badgeEl.style.display = 'none';
          } else {
            badgeEl.style.display = 'flex';
            badgeEl.style.transform = `translate3d(${sx.toFixed(1)}px, ${sy.toFixed(1)}px, 0) translate(-50%, -50%) scale(${iconScale.toFixed(3)})`;
            badgeEl.style.opacity = isLit ? '1' : '0.26';
          }
        }
      }

      const labelEl = labelEls.get(n.id);
      if (labelEl) {
        if (!onScreen) {
          labelEl.style.display = 'none';
          continue;
        }

        let targetOpacity = 0;
        if (isPrimary || (activeId && isLit)) {
          targetOpacity = 1;
        } else if (showLabels) {
          if (n.kind === 'project') {
            targetOpacity = Math.min(1, Math.max(0, (camZoom - 0.22) / 0.28));
          } else {
            targetOpacity = Math.min(1, Math.max(0, (camZoom - fadeThreshold) / 0.42));
          }
          if (!isLit) {
            targetOpacity *= 0.16;
          }
        }

        if (targetOpacity < 0.03) {
          labelEl.style.display = 'none';
        } else {
          const degBoost = n.kind === 'object' ? Math.min(2.6, Math.sqrt(n.degree) * 0.65) : 0;
          const yOffset =
            n.kind === 'project'
              ? hubRadiusPx + 7
              : (dotSize + degBoost) * Math.max(0.55, camZoom) + 6;
          labelEl.style.display = 'block';
          labelEl.style.transform = `translate3d(${sx.toFixed(1)}px, ${(sy + yOffset).toFixed(1)}px, 0) translate(-50%, 0)`;
          labelEl.style.opacity = targetOpacity.toFixed(2);
          labelEl.style.color = isPrimary ? '#FFFFFF' : n.kind === 'project' ? '#F5F5F5' : '#D4D4D8';
        }
      }
    }
  }

  function startFrameLoop(): void {
    const tick = () => {
      rafId = requestAnimationFrame(tick);

      if (sim.alpha > 0 || draggedNode) {
        sim.step({
          repulsion: graphSettingsStore.repulsion,
          linkDistance: graphSettingsStore.linkDistance,
          centerGravity: graphSettingsStore.centerGravity,
        });
        dirtyDraw = true;
      }

      if (dirtyDraw) {
        dirtyDraw = false;
        drawScene();
      }
    };
    rafId = requestAnimationFrame(tick);
  }

  function updateHoverFromPoint(sx: number, sy: number): GraphNode | null {
    const w = screenToWorld(sx, sy);
    const hit = sim.findNodeAt(w.x, w.y, camZoom, graphSettingsStore.nodeSize);
    const nextId = hit ? hit.id : null;
    if (nextId !== hoveredNodeId) {
      hoveredNodeId = nextId;
      hoveredSummary = hit
        ? {
            id: hit.id,
            title: hit.title,
            color: hit.color,
            kind: hit.kind,
            projectTitle: projectTitleMap.get(hit.projectId) ?? hit.title,
          }
        : null;
      dirtyDraw = true;
    }
    if (canvasEl) {
      canvasEl.style.cursor = hit ? 'pointer' : isPanning ? 'grabbing' : 'grab';
    }
    return hit;
  }

  function handlePointerDown(e: PointerEvent): void {
    if (!canvasEl) return;
    canvasEl.setPointerCapture(e.pointerId);
    const rect = canvasEl.getBoundingClientRect();
    const sx = e.clientX - rect.left;
    const sy = e.clientY - rect.top;

    activePointers.set(e.pointerId, { x: sx, y: sy });

    if (activePointers.size === 2) {
      const pts = [...activePointers.values()];
      pinchStartDist = Math.hypot(pts[1].x - pts[0].x, pts[1].y - pts[0].y) || 1;
      pinchStartZoom = camZoom;
      draggedNode = null;
      isPanning = false;
      return;
    }

    pointerDownPos = { x: sx, y: sy };
    draggingMoved = false;

    const hit = updateHoverFromPoint(sx, sy);
    if (hit) {
      draggedNode = hit;
      hit.pinned = true;
      sim.reheat(0.45);
    } else {
      isPanning = true;
      panStartCam = { x: camX, y: camY };
      if (canvasEl) canvasEl.style.cursor = 'grabbing';
    }
  }

  function handlePointerMove(e: PointerEvent): void {
    if (!canvasEl) return;
    const rect = canvasEl.getBoundingClientRect();
    const sx = e.clientX - rect.left;
    const sy = e.clientY - rect.top;

    if (activePointers.has(e.pointerId)) {
      activePointers.set(e.pointerId, { x: sx, y: sy });
    }

    if (activePointers.size === 2) {
      const pts = [...activePointers.values()];
      const dist = Math.hypot(pts[1].x - pts[0].x, pts[1].y - pts[0].y) || 1;
      const midX = (pts[0].x + pts[1].x) * 0.5;
      const midY = (pts[0].y + pts[1].y) * 0.5;
      const nextZoom = Math.max(0.16, Math.min(4.5, pinchStartZoom * (dist / pinchStartDist)));
      const ratio = nextZoom / camZoom;
      camX = midX - (midX - camX) * ratio;
      camY = midY - (midY - camY) * ratio;
      camZoom = nextZoom;
      dirtyDraw = true;
      return;
    }

    if (draggedNode) {
      if (Math.hypot(sx - pointerDownPos.x, sy - pointerDownPos.y) > 4) {
        draggingMoved = true;
      }
      const w = screenToWorld(sx, sy);
      draggedNode.x = w.x;
      draggedNode.y = w.y;
      sim.reheat(0.35);
      dirtyDraw = true;
      return;
    }

    if (isPanning) {
      const dx = sx - pointerDownPos.x;
      const dy = sy - pointerDownPos.y;
      if (Math.hypot(dx, dy) > 4) {
        draggingMoved = true;
      }
      camX = panStartCam.x + dx;
      camY = panStartCam.y + dy;
      dirtyDraw = true;
      return;
    }

    updateHoverFromPoint(sx, sy);
  }

  function handlePointerUp(e: PointerEvent): void {
    if (!canvasEl) return;
    if (canvasEl.hasPointerCapture(e.pointerId)) {
      canvasEl.releasePointerCapture(e.pointerId);
    }
    const rect = canvasEl.getBoundingClientRect();
    const sx = e.clientX - rect.left;
    const sy = e.clientY - rect.top;

    activePointers.delete(e.pointerId);

    const wasClick = !draggingMoved && activePointers.size === 0;
    const clickedNode = draggedNode;

    if (draggedNode) {
      draggedNode.pinned = false;
      draggedNode = null;
    }
    isPanning = false;

    if (wasClick) {
      const hit = clickedNode ?? updateHoverFromPoint(sx, sy);
      if (hit) {
        if (hit.kind === 'object') {
          workspaceStore.openObjectEditor(hit.entityId);
        } else if (hit.projectId === 'inbox') {
          appStore.rightPanelMode = 'inbox';
          appStore.showRightDrawer = true;
        } else {
          workspaceStore.navigateTo({ kind: 'project', projectId: hit.projectId });
        }
      }
    } else if (canvasEl) {
      canvasEl.style.cursor = hoveredNodeId ? 'pointer' : 'grab';
    }
  }

  function handlePointerLeave(): void {
    if (!draggedNode && !isPanning && hoveredNodeId !== null) {
      hoveredNodeId = null;
      hoveredSummary = null;
      dirtyDraw = true;
    }
  }

  function handleWheel(e: WheelEvent): void {
    e.preventDefault();
    if (!canvasEl) return;
    const rect = canvasEl.getBoundingClientRect();
    const sx = e.clientX - rect.left;
    const sy = e.clientY - rect.top;
    const intensity = e.ctrlKey ? 0.012 : 0.0018;
    const factor = Math.exp(-e.deltaY * intensity);
    zoomBy(factor, sx, sy);
  }

  // Re-sync data when workspace objects/projects or settings change
  $effect(() => {
    void workspaceStore.allObjects;
    void workspaceStore.projects;
    void graphSettingsStore.showInbox;
    void graphSettingsStore.showCompleted;
    void graphSettingsStore.showProjectLinks;
    void graphSettingsStore.showSubprojectLinks;
    void graphSettingsStore.showObjectLinks;
    void relations;
    rebuildGraph(true);
  });

  // React to display & physics sliders in real time
  $effect(() => {
    void graphSettingsStore.searchQuery;
    void graphSettingsStore.showLabels;
    void graphSettingsStore.nodeSize;
    void graphSettingsStore.fontSize;
    void graphSettingsStore.labelFadeThreshold;
    void graphSettingsStore.edgeOpacity;
    dirtyDraw = true;
  });

  $effect(() => {
    void graphSettingsStore.repulsion;
    void graphSettingsStore.linkDistance;
    void graphSettingsStore.centerGravity;
    sim.reheat(0.5);
  });

  $effect(() => {
    if (graphSettingsStore.fitNonce !== lastFitNonce) {
      lastFitNonce = graphSettingsStore.fitNonce;
      fitToScreen();
    }
  });

  $effect(() => {
    if (graphSettingsStore.restartNonce !== lastRestartNonce) {
      lastRestartNonce = graphSettingsStore.restartNonce;
      rebuildGraph(false);
      sim.reheat(1.0);
      for (let i = 0; i < 45; i++) {
        sim.step({
          repulsion: graphSettingsStore.repulsion,
          linkDistance: graphSettingsStore.linkDistance,
          centerGravity: graphSettingsStore.centerGravity,
        });
      }
      fitToScreen();
    }
  });

  onMount(() => {
    let disposed = false;
    let observer: ResizeObserver | null = null;

    if (containerEl) {
      viewWidth = Math.max(200, containerEl.clientWidth);
      viewHeight = Math.max(200, containerEl.clientHeight);
      camX = viewWidth / 2;
      camY = viewHeight / 2;
    }

    const initGraph = async () => {
      await loadRelations();
      if (disposed || !canvasEl || !containerEl) return;

      const app = new Application();
      try {
        await app.init({
          canvas: canvasEl,
          width: viewWidth,
          height: viewHeight,
          background: 0x000000,
          antialias: true,
          resolution: Math.min(window.devicePixelRatio || 1, 2),
          autoDensity: true,
          preference: ['webgl', 'canvas'],
        });
        if (disposed) {
          app.destroy(false, { children: true });
          return;
        }
        pixiApp = app;
        worldContainer = new Container();
        edgeGfx = new Graphics();
        nodeGfx = new Graphics();
        worldContainer.addChild(edgeGfx, nodeGfx);
        app.stage.addChild(worldContainer);
      } catch {
        // Fallback cleanly to Canvas2D if WebGL is unavailable
        const dpr = Math.min(window.devicePixelRatio || 1, 2);
        canvasEl.width = Math.round(viewWidth * dpr);
        canvasEl.height = Math.round(viewHeight * dpr);
        fallbackCtx = canvasEl.getContext('2d');
      }

      rebuildGraph(true);

      observer = new ResizeObserver((entries) => {
        for (const entry of entries) {
          const nextW = Math.max(200, Math.round(entry.contentRect.width));
          const nextH = Math.max(200, Math.round(entry.contentRect.height));
          if (nextW === viewWidth && nextH === viewHeight) continue;
          const dw = (nextW - viewWidth) * 0.5;
          const dh = (nextH - viewHeight) * 0.5;
          viewWidth = nextW;
          viewHeight = nextH;
          camX += dw;
          camY += dh;
          if (pixiApp) {
            pixiApp.renderer.resize(nextW, nextH);
          } else if (canvasEl) {
            const dpr = Math.min(window.devicePixelRatio || 1, 2);
            canvasEl.width = Math.round(nextW * dpr);
            canvasEl.height = Math.round(nextH * dpr);
          }
          dirtyDraw = true;
        }
      });
      observer.observe(containerEl);

      startFrameLoop();
    };

    void initGraph();

    return () => {
      disposed = true;
      observer?.disconnect();
    };
  });

  onDestroy(() => {
    if (rafId !== null) {
      cancelAnimationFrame(rafId);
      rafId = null;
    }
    if (pixiApp) {
      pixiApp.destroy(false, { children: true, texture: true, textureSource: true });
      pixiApp = null;
    }
    worldContainer = null;
    edgeGfx = null;
    nodeGfx = null;
  });
</script>

<div
  bind:this={containerEl}
  class="relative w-full h-full bg-[#000000] overflow-hidden select-none"
>
  <canvas
    bind:this={canvasEl}
    class="block w-full h-full touch-none cursor-grab"
    onpointerdown={handlePointerDown}
    onpointermove={handlePointerMove}
    onpointerup={handlePointerUp}
    onpointercancel={handlePointerUp}
    onpointerleave={handlePointerLeave}
    onwheel={handleWheel}
  ></canvas>

  <!-- Crisp Screen-Space Project Icons & Obsidian LOD Labels -->
  <div class="pointer-events-none absolute inset-0 overflow-hidden">
    {#each overlayNodes as node (node.id)}
      {#if node.kind === 'project'}
        <div
          use:bindProjectBadge={node.id}
          style="display: none;"
          class="absolute left-0 top-0 items-center justify-center will-change-transform"
        >
          <AppIcon name={node.icon} size={17} color={node.color} />
        </div>
      {/if}

      <div
        use:bindNodeLabel={node.id}
        style="display: none; font-size: {node.kind === 'project'
          ? graphSettingsStore.fontSize + 1.5
          : graphSettingsStore.fontSize}px; text-shadow: 0 1px 4px rgba(0, 0, 0, 0.96), 0 0 2px rgba(0, 0, 0, 0.9);"
        class="absolute left-0 top-0 max-w-[168px] truncate whitespace-nowrap text-center leading-tight will-change-transform {node.kind === 'project'
          ? 'font-headline font-semibold tracking-[-0.01em]'
          : 'font-normal tracking-normal'}"
      >
        {node.title}
      </div>
    {/each}
  </div>

  <!-- Top-left Active Node Hover Pill -->
  {#if hoveredSummary}
    <div
      class="pointer-events-none absolute top-3 left-3 z-10 flex items-center gap-2 rounded-full bg-[#141414]/90 border border-[var(--border-default)] px-3 py-1.5 max-w-[75%] backdrop-blur-sm"
    >
      <span
        class="h-2.5 w-2.5 rounded-full shrink-0"
        style="background-color: {hoveredSummary.color};"
      ></span>
      <span class="text-xs font-medium text-[var(--text-primary)] truncate">
        {hoveredSummary.title}
      </span>
      {#if hoveredSummary.kind === 'object'}
        <span class="text-[11px] text-[var(--text-secondary)] shrink-0 truncate max-w-[110px]">
          · {hoveredSummary.projectTitle}
        </span>
      {/if}
    </div>
  {/if}

  <!-- Bottom-left Graph Controls & Stats (safely left of bottom-right FAB) -->
  <div
    class="absolute bottom-16 md:bottom-4 left-3 z-10 flex flex-wrap items-center gap-2"
  >
    <div
      class="flex items-center gap-0.5 rounded-full bg-[#141414]/88 border border-[var(--border-default)] p-1 backdrop-blur-sm"
    >
      <button
        type="button"
        onclick={() => zoomBy(0.8)}
        aria-label={i18n.t('graph.zoom_out')}
        title={i18n.t('graph.zoom_out')}
        class="h-7 w-7 inline-flex items-center justify-center rounded-full text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--surface-card)] transition-colors"
      >
        <UI_ICONS.Minus size={14} />
      </button>
      <button
        type="button"
        onclick={() => zoomBy(1.25)}
        aria-label={i18n.t('graph.zoom_in')}
        title={i18n.t('graph.zoom_in')}
        class="h-7 w-7 inline-flex items-center justify-center rounded-full text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--surface-card)] transition-colors"
      >
        <UI_ICONS.Plus size={14} />
      </button>
      <button
        type="button"
        onclick={() => fitToScreen()}
        aria-label={i18n.t('graph.fit_view')}
        title={i18n.t('graph.fit_view')}
        class="h-7 w-7 inline-flex items-center justify-center rounded-full text-[var(--text-secondary)] hover:text-[var(--accent)] hover:bg-[var(--surface-card)] transition-colors"
      >
        <UI_ICONS.Maximize2 size={13} />
      </button>
    </div>

    <div
      class="hidden sm:flex items-center rounded-full bg-[#141414]/80 border border-[var(--border-default)] px-3 py-1 text-[11px] font-mono-num text-[var(--text-secondary)] backdrop-blur-sm"
    >
      {i18n.t('graph.stats', {
        projects: stats.projects,
        objects: stats.objects,
        edges: stats.edges,
      })}
    </div>
  </div>

  <!-- Empty state -->
  {#if isEmptyGraph}
    <div class="pointer-events-none absolute inset-0 flex items-center justify-center p-6">
      <div class="max-w-xs text-center text-sm text-[var(--text-secondary)] rounded-2xl bg-[#121212] border border-[var(--border-default)] px-4 py-3">
        {i18n.t('graph.empty')}
      </div>
    </div>
  {/if}
</div>
