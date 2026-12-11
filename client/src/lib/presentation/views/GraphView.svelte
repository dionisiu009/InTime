<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { Application, Container, Graphics } from 'pixi.js';
  import { appStore } from '$lib/application/appStore.svelte';
  import { graphSettingsStore } from '$lib/application/graphSettingsStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import {
    GraphSimulation,
    type GraphEdge,
    type GraphNode,
  } from '$lib/domain/graphLayout';
  import type {
    ObjectRelationEdgeDto,
    ProjectGravityDto,
    SemanticEdgeDto,
  } from '$lib/domain/types';
  import { i18n } from '$lib/i18n/index.svelte';
  import {
    fetchServerEmbeddingStatus,
    syncWorkspaceWithServer,
    type ServerEmbeddingStatus,
  } from '$lib/infrastructure/embeddings';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import { ipc, isTauriRuntime } from '$lib/infrastructure/ipc';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';

  let containerEl: HTMLDivElement | undefined = $state();
  let canvasEl: HTMLCanvasElement | undefined = $state();

  let relations = $state<ObjectRelationEdgeDto[]>([]);
  let semanticEdges = $state<SemanticEdgeDto[]>([]);
  let projectGravities = $state<ProjectGravityDto[]>([]);
  let isEmptyGraph = $state(false);
  let stats = $state({ projects: 0, objects: 0, edges: 0 });
  let serverStatus = $state<ServerEmbeddingStatus | null>(null);
  let syncingServer = $state(false);

  let hoveredSummary = $state<{
    id: string;
    title: string;
    color: string;
    kind: 'project' | 'object';
    projectTitle: string;
  } | null>(null);

  let selectedSemanticEdge = $state<{
    edgeId: string;
    sourceEntityId: string;
    targetEntityId: string;
    sourceTitle: string;
    targetTitle: string;
    similarity: number;
    model: string;
  } | null>(null);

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

  const sim = new GraphSimulation();
  let camX = 0;
  let camY = 0;
  let camZoom = 1;
  let viewWidth = 800;
  let viewHeight = 600;
  let centeredOnce = false;

  let pixiApp: Application | null = null;
  let worldContainer: Container | null = null;
  let auraGfx: Graphics | null = null;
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

  const typeLabelsMap = $derived.by(() => ({
    task: i18n.t('type.task'),
    note: i18n.t('type.note'),
    habit: i18n.t('type.habit'),
    person: i18n.t('type.person'),
    transaction: i18n.t('type.transaction'),
    file: i18n.t('type.file'),
    meeting: i18n.t('type.meeting'),
    voice_note: i18n.t('type.voice_note'),
    link: i18n.t('type.link'),
    significant_date: i18n.t('type.significant_date'),
    book: i18n.t('type.book'),
    secret: i18n.t('type.secret'),
  }));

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

  async function loadGraphData(): Promise<void> {
    if (!isTauriRuntime()) {
      relations = [];
      semanticEdges = [];
      projectGravities = [];
      return;
    }
    try {
      const [rels, sems, gravs] = await Promise.all([
        ipc.listAllObjectRelations(),
        ipc.listSemanticEdges(0.68),
        ipc.listProjectGravities(),
      ]);
      relations = rels;
      semanticEdges = sems;
      projectGravities = gravs;
    } catch {
      relations = [];
      semanticEdges = [];
      projectGravities = [];
    }
  }

  function rebuildGraph(preservePositions = true): void {
    sim.rebuild(
      {
        projects: workspaceStore.projects,
        objects: workspaceStore.allObjects,
        relations,
        semanticEdges,
        projectGravities,
        inboxLabel: i18n.t('graph.inbox_label'),
        typeLabels: typeLabelsMap,
        showInbox: graphSettingsStore.showInbox,
        showCompleted: graphSettingsStore.showCompleted,
        showProjectLinks: graphSettingsStore.showProjectLinks,
        showSubprojectLinks: graphSettingsStore.showSubprojectLinks,
        showObjectLinks: graphSettingsStore.showObjectLinks,
        showSemanticLinks: graphSettingsStore.showSemanticLinks,
        similarityThreshold: graphSettingsStore.similarityThreshold,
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
      for (let i = 0; i < 42; i++) {
        sim.step({
          repulsion: graphSettingsStore.repulsion,
          linkDistance: graphSettingsStore.linkDistance,
          centerGravity: graphSettingsStore.centerGravity,
          goalGravityMode: graphSettingsStore.goalGravityMode,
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

  function visibleSemanticIndices(activeId: string | null): Set<number> {
    const out = new Set<number>();
    if (!graphSettingsStore.showSemanticLinks) return out;
    const hoverLens = graphSettingsStore.hoverLensMode;
    const edges = sim.edges;

    if (selectedSemanticEdge) {
      const idx = edges.findIndex((e) => e.id === selectedSemanticEdge?.edgeId);
      if (idx >= 0) out.add(idx);
    }

    if (!hoverLens) {
      for (let i = 0; i < edges.length; i++) {
        if (edges[i].kind === 'semantic') out.add(i);
      }
      return out;
    }

    if (activeId) {
      const knn = sim.semanticNeighbors.get(activeId) ?? [];
      for (let i = 0; i < Math.min(5, knn.length); i++) {
        out.add(knn[i].edgeIdx);
      }
      return out;
    }

    // Idle Hover Lens mode: show strongest >= 0.90 edges + top-1 bridge per object >= 0.82
    for (let i = 0; i < edges.length; i++) {
      if (edges[i].kind === 'semantic' && edges[i].similarity >= 0.9) {
        out.add(i);
      }
    }
    for (const list of sim.semanticNeighbors.values()) {
      if (list.length > 0 && list[0].similarity >= 0.82) {
        out.add(list[0].edgeIdx);
      }
    }
    return out;
  }

  function drawDashedLine(
    g: Graphics,
    x1: number,
    y1: number,
    x2: number,
    y2: number,
    dashLen: number,
    gapLen: number,
    width: number,
    color: number,
    alpha: number,
  ): void {
    const dx = x2 - x1;
    const dy = y2 - y1;
    const len = Math.hypot(dx, dy);
    if (len < 1) return;
    const ux = dx / len;
    const uy = dy / len;
    const step = dashLen + gapLen;
    let pos = 0;
    while (pos < len) {
      const end = Math.min(len, pos + dashLen);
      g.moveTo(x1 + ux * pos, y1 + uy * pos)
        .lineTo(x1 + ux * end, y1 + uy * end)
        .stroke({ width, color, alpha });
      pos += step;
    }
  }

  function drawClusterAuras(g: Graphics): void {
    g.clear();
    if (!graphSettingsStore.showClusterAuras || !graphSettingsStore.showSemanticLinks) return;

    const visited = new Set<string>();
    const nodes = sim.nodes;
    for (const n of nodes) {
      if (n.kind !== 'object' || visited.has(n.id)) continue;
      const semList = sim.semanticNeighbors.get(n.id);
      if (!semList || semList.length === 0) continue;

      // BFS component along semantic edges
      const comp: GraphNode[] = [];
      const stack = [n.id];
      visited.add(n.id);
      while (stack.length > 0) {
        const curId = stack.pop()!;
        const curNode = sim.nodeById.get(curId);
        if (curNode) comp.push(curNode);
        const neigh = sim.semanticNeighbors.get(curId) ?? [];
        for (const item of neigh) {
          if (!visited.has(item.neighborId)) {
            visited.add(item.neighborId);
            stack.push(item.neighborId);
          }
        }
      }

      if (comp.length < 2) continue;
      let cx = 0;
      let cy = 0;
      for (const cn of comp) {
        cx += cn.x;
        cy += cn.y;
      }
      cx /= comp.length;
      cy /= comp.length;

      let maxR = 24;
      for (const cn of comp) {
        const d = Math.hypot(cn.x - cx, cn.y - cy);
        if (d > maxR) maxR = d;
      }
      if (maxR > 150) continue;
      const radius = Math.min(135, maxR + 28);
      const col = comp[0].colorNum;
      g.circle(cx, cy, radius).fill({ color: col, alpha: 0.04 });
      g.circle(cx, cy, radius * 0.65).fill({ color: col, alpha: 0.03 });
    }
  }

  function drawScene(): void {
    const matchedIds = computeSearchMatchIds();
    const activeId = hoveredNodeId;
    const visSem = visibleSemanticIndices(activeId);

    const activeNeighbors = new Set<string>();
    if (activeId) {
      const adj = sim.adjacency.get(activeId);
      if (adj) {
        for (const nid of adj) activeNeighbors.add(nid);
      }
      for (const idx of visSem) {
        const e = sim.edges[idx];
        if (e.source === activeId) activeNeighbors.add(e.target);
        if (e.target === activeId) activeNeighbors.add(e.source);
      }
    }

    const hasHighlight = Boolean(activeId || matchedIds);

    const isNodeHighlighted = (id: string): boolean => {
      if (activeId) {
        return id === activeId || activeNeighbors.has(id);
      }
      if (matchedIds) {
        return matchedIds.has(id);
      }
      return true;
    };

    const isEdgeHighlighted = (edge: GraphEdge): boolean => {
      if (activeId) {
        return edge.source === activeId || edge.target === activeId;
      }
      if (matchedIds) {
        return matchedIds.has(edge.source) || matchedIds.has(edge.target);
      }
      return true;
    };

    const baseEdgeAlpha = graphSettingsStore.edgeOpacity;
    const dotBaseSize = graphSettingsStore.nodeSize;
    const invScale = 1 / Math.max(0.35, Math.min(2.2, camZoom));
    const projWorldRadius = hubScreenRadius(camZoom) / camZoom;
    const dotWorldBoost = camZoom < 0.48 ? Math.pow(0.48 / camZoom, 0.55) : 1;
    const goalGravity = graphSettingsStore.goalGravityMode;

    if (worldContainer && auraGfx && edgeGfx && nodeGfx) {
      worldContainer.position.set(camX, camY);
      worldContainer.scale.set(camZoom);

      drawClusterAuras(auraGfx);

      edgeGfx.clear();
      const edges = sim.edges;
      const nodes = sim.nodes;

      for (let i = 0; i < edges.length; i++) {
        const e = edges[i];
        const a = nodes[e.sourceIdx];
        const b = nodes[e.targetIdx];

        if (e.kind === 'semantic') {
          if (!visSem.has(i)) continue;
          const isSelected = selectedSemanticEdge?.edgeId === e.id;
          const lit = isEdgeHighlighted(e);
          const simNorm = Math.max(0, Math.min(1, (e.similarity - 0.7) / 0.25));
          const semAlpha = isSelected
            ? 0.92
            : lit
              ? hasHighlight
                ? 0.45 + simNorm * 0.42
                : 0.15 + simNorm * 0.5
              : 0.06;
          const semWidth = (isSelected ? 2.1 : 0.95 + simNorm * 1.15) * invScale;
          const semColor = isSelected ? 0xff7a00 : 0xa1a8b8;
          drawDashedLine(
            edgeGfx,
            a.x,
            a.y,
            b.x,
            b.y,
            6 * invScale,
            4.5 * invScale,
            semWidth,
            semColor,
            semAlpha,
          );
          continue;
        }

        const lit = isEdgeHighlighted(e);
        let width = 1.0 * invScale;
        let alpha = baseEdgeAlpha;

        if (e.kind === 'subproject') {
          width = (lit && hasHighlight ? 2.2 : 1.35) * invScale;
          alpha = lit ? (hasHighlight ? 0.9 : Math.min(0.68, baseEdgeAlpha + 0.14)) : 0.07;
        } else if (e.kind === 'object_relation') {
          width = (lit && hasHighlight ? 2.0 : e.crossProject ? 1.3 : 1.1) * invScale;
          alpha = lit
            ? hasHighlight
              ? 0.92
              : Math.min(0.84, baseEdgeAlpha + (e.crossProject ? 0.24 : 0.14))
            : 0.065;
        } else {
          width = (lit && hasHighlight ? 1.55 : 0.9) * invScale;
          alpha = lit ? (hasHighlight ? 0.8 : baseEdgeAlpha * 0.78) : 0.055;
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

        const gravityDim = goalGravity && n.gravityScore < 0.32 ? 0.45 : 1.0;
        const fillAlpha = (!lit ? 0.15 : n.completed ? 0.52 : 0.96) * gravityDim;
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
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const ctx = fallbackCtx;
      ctx.save();
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.fillStyle = '#000000';
      ctx.fillRect(0, 0, viewWidth, viewHeight);
      ctx.translate(camX, camY);
      ctx.scale(camZoom, camZoom);

      for (let i = 0; i < sim.edges.length; i++) {
        const e = sim.edges[i];
        if (e.kind === 'semantic' && !visSem.has(i)) continue;
        const a = sim.nodes[e.sourceIdx];
        const b = sim.nodes[e.targetIdx];
        const lit = isEdgeHighlighted(e);
        ctx.setLineDash(e.kind === 'semantic' ? [5 * invScale, 4 * invScale] : []);
        ctx.lineWidth = (e.kind === 'object_relation' ? 1.2 : 0.9) * invScale;
        ctx.globalAlpha = lit ? (hasHighlight ? 0.8 : baseEdgeAlpha) : 0.08;
        ctx.strokeStyle = e.kind === 'semantic' ? '#94a3b8' : b.color;
        ctx.beginPath();
        ctx.moveTo(a.x, a.y);
        ctx.lineTo(b.x, b.y);
        ctx.stroke();
      }
      ctx.setLineDash([]);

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
    activeNeighbors: Set<string>,
    hasHighlight: boolean,
  ): void {
    const dotSize = graphSettingsStore.nodeSize;
    const showLabels = graphSettingsStore.showLabels;
    const fadeThreshold = graphSettingsStore.labelFadeThreshold;
    const fontPx = graphSettingsStore.fontSize;
    const hubRadiusPx = hubScreenRadius(camZoom);
    const iconScale = hubRadiusPx / 18.5;

    interface LabelCandidate {
      node: GraphNode;
      sx: number;
      sy: number;
      opacity: number;
      priority: number;
      isPrimary: boolean;
    }

    const candidates: LabelCandidate[] = [];

    for (let i = 0; i < sim.nodes.length; i++) {
      const n = sim.nodes[i];
      const sx = n.x * camZoom + camX;
      const sy = n.y * camZoom + camY;
      const onScreen = sx > -120 && sx < viewWidth + 120 && sy > -80 && sy < viewHeight + 80;

      const isPrimary = activeId === n.id || Boolean(matchedIds?.has(n.id));
      const isLit = !hasHighlight
        ? true
        : activeId
          ? n.id === activeId || activeNeighbors.has(n.id)
          : Boolean(matchedIds?.has(n.id));

      if (n.kind === 'project') {
        const badgeEl = projectBadgeEls.get(n.id);
        if (badgeEl) {
          if (!onScreen) {
            badgeEl.style.display = 'none';
          } else {
            badgeEl.style.display = 'flex';
            badgeEl.style.transform = `translate3d(${sx.toFixed(1)}px, ${sy.toFixed(1)}px, 0) translate(-50%, -50%) scale(${iconScale.toFixed(3)})`;
            badgeEl.style.opacity = isLit ? '1' : '0.22';
          }
        }
      }

      const labelEl = labelEls.get(n.id);
      if (!labelEl) continue;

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
          targetOpacity *= 0.14;
        }
      }

      if (targetOpacity < 0.03) {
        labelEl.style.display = 'none';
        continue;
      }

      const priority =
        (isPrimary ? 1000 : 0) +
        (activeId && isLit ? 500 : 0) +
        (n.kind === 'project' ? 200 : 0) +
        n.degree;

      candidates.push({ node: n, sx, sy, opacity: targetOpacity, priority, isPrimary });
    }

    // Label collision avoidance (prioritize hovered, projects, high-degree nodes)
    candidates.sort((a, b) => b.priority - a.priority);
    const placedBoxes: Array<{ l: number; r: number; t: number; b: number }> = [];

    for (const c of candidates) {
      const n = c.node;
      const labelEl = labelEls.get(n.id);
      if (!labelEl) continue;

      const degBoost = n.kind === 'object' ? Math.min(2.6, Math.sqrt(n.degree) * 0.65) : 0;
      const yOffset =
        n.kind === 'project'
          ? hubRadiusPx + 7
          : (dotSize + degBoost) * Math.max(0.55, camZoom) + 6;
      const lx = c.sx;
      const ly = c.sy + yOffset;
      const estW = Math.min(168, Math.max(36, n.title.length * fontPx * 0.56));
      const estH = fontPx + 6;
      const box = {
        l: lx - estW * 0.5 - 3,
        r: lx + estW * 0.5 + 3,
        t: ly - 2,
        b: ly + estH + 2,
      };

      const collides =
        !c.isPrimary &&
        !(activeId && activeNeighbors.has(n.id)) &&
        placedBoxes.some(
          (p) => !(box.r < p.l || box.l > p.r || box.b < p.t || box.t > p.b),
        );

      if (collides) {
        labelEl.style.display = 'none';
        continue;
      }

      placedBoxes.push(box);
      labelEl.style.display = 'block';
      labelEl.style.transform = `translate3d(${lx.toFixed(1)}px, ${ly.toFixed(1)}px, 0) translate(-50%, 0)`;
      labelEl.style.opacity = c.opacity.toFixed(2);
      labelEl.style.color = c.isPrimary ? '#FFFFFF' : n.kind === 'project' ? '#F5F5F5' : '#D4D4D8';
    }
  }

  function pointToSegmentDist(
    px: number,
    py: number,
    ax: number,
    ay: number,
    bx: number,
    by: number,
  ): number {
    const vx = bx - ax;
    const vy = by - ay;
    const lenSq = vx * vx + vy * vy;
    if (lenSq < 1e-6) return Math.hypot(px - ax, py - ay);
    const t = Math.max(0, Math.min(1, ((px - ax) * vx + (py - ay) * vy) / lenSq));
    return Math.hypot(px - (ax + t * vx), py - (ay + t * vy));
  }

  function findSemanticEdgeAt(wx: number, wy: number): GraphEdge | null {
    if (!graphSettingsStore.showSemanticLinks) return null;
    const visSem = visibleSemanticIndices(hoveredNodeId);
    const maxDist = 11 / Math.max(0.45, camZoom);
    let best: GraphEdge | null = null;
    let bestDist = maxDist;

    for (const idx of visSem) {
      const e = sim.edges[idx];
      if (!e || e.kind !== 'semantic') continue;
      const a = sim.nodes[e.sourceIdx];
      const b = sim.nodes[e.targetIdx];
      const d = pointToSegmentDist(wx, wy, a.x, a.y, b.x, b.y);
      if (d < bestDist) {
        bestDist = d;
        best = e;
      }
    }
    return best;
  }

  function startFrameLoop(): void {
    const tick = () => {
      rafId = requestAnimationFrame(tick);

      if (sim.alpha > 0 || draggedNode) {
        sim.step({
          repulsion: graphSettingsStore.repulsion,
          linkDistance: graphSettingsStore.linkDistance,
          centerGravity: graphSettingsStore.centerGravity,
          goalGravityMode: graphSettingsStore.goalGravityMode,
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
      const overEdge = !hit && Boolean(findSemanticEdgeAt(w.x, w.y));
      canvasEl.style.cursor = hit || overEdge ? 'pointer' : isPanning ? 'grabbing' : 'grab';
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
        selectedSemanticEdge = null;
        if (hit.kind === 'object') {
          workspaceStore.openObjectEditor(hit.entityId);
        } else if (hit.projectId === 'inbox') {
          appStore.rightPanelMode = 'inbox';
          appStore.showRightDrawer = true;
        } else {
          workspaceStore.navigateTo({ kind: 'project', projectId: hit.projectId });
        }
      } else {
        const w = screenToWorld(sx, sy);
        const edgeHit = findSemanticEdgeAt(w.x, w.y);
        if (edgeHit) {
          const a = sim.nodes[edgeHit.sourceIdx];
          const b = sim.nodes[edgeHit.targetIdx];
          selectedSemanticEdge = {
            edgeId: edgeHit.id,
            sourceEntityId: a.entityId,
            targetEntityId: b.entityId,
            sourceTitle: a.title,
            targetTitle: b.title,
            similarity: edgeHit.similarity,
            model: edgeHit.model ?? 'semantic',
          };
          dirtyDraw = true;
        } else if (selectedSemanticEdge) {
          selectedSemanticEdge = null;
          dirtyDraw = true;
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

  async function pinSelectedSemanticEdge(): Promise<void> {
    if (!selectedSemanticEdge) return;
    const { sourceEntityId, targetEntityId } = selectedSemanticEdge;
    await ipc.pinSemanticEdge(sourceEntityId, targetEntityId);
    selectedSemanticEdge = null;
    await loadGraphData();
    appStore.showToast(i18n.t('graph.edge_pinned'));
  }

  async function syncWithServerAndRefresh(): Promise<void> {
    if (syncingServer) return;
    syncingServer = true;
    try {
      const serverUrl = appStore.settings.syncServerUrl;
      const spaceId = appStore.settings.spaceId || 'default';
      const apiKeys = appStore.settings.embeddingApiKeys ?? [];
      const [syncRes, st] = await Promise.all([
        syncWorkspaceWithServer(serverUrl, spaceId, workspaceStore.allObjects, apiKeys),
        fetchServerEmbeddingStatus(serverUrl, spaceId),
      ]);
      serverStatus = st;
      if (syncRes.pulled > 0) {
        await loadGraphData();
      }
    } finally {
      syncingServer = false;
    }
  }

  $effect(() => {
    void workspaceStore.allObjects;
    void workspaceStore.projects;
    void graphSettingsStore.showInbox;
    void graphSettingsStore.showCompleted;
    void graphSettingsStore.showProjectLinks;
    void graphSettingsStore.showSubprojectLinks;
    void graphSettingsStore.showObjectLinks;
    void graphSettingsStore.showSemanticLinks;
    void graphSettingsStore.similarityThreshold;
    void relations;
    void semanticEdges;
    void projectGravities;
    rebuildGraph(true);
  });

  $effect(() => {
    void graphSettingsStore.searchQuery;
    void graphSettingsStore.showLabels;
    void graphSettingsStore.hoverLensMode;
    void graphSettingsStore.showClusterAuras;
    void graphSettingsStore.goalGravityMode;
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
    void graphSettingsStore.goalGravityMode;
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
          goalGravityMode: graphSettingsStore.goalGravityMode,
        });
      }
      fitToScreen();
    }
  });

  onMount(() => {
    let disposed = false;
    let observer: ResizeObserver | null = null;
    let syncInterval: ReturnType<typeof setInterval> | null = null;

    if (containerEl) {
      viewWidth = Math.max(200, containerEl.clientWidth);
      viewHeight = Math.max(200, containerEl.clientHeight);
      camX = viewWidth / 2;
      camY = viewHeight / 2;
    }

    const initGraph = async () => {
      await loadGraphData();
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
        auraGfx = new Graphics();
        edgeGfx = new Graphics();
        nodeGfx = new Graphics();
        worldContainer.addChild(auraGfx, edgeGfx, nodeGfx);
        app.stage.addChild(worldContainer);
      } catch {
        const dpr = Math.min(window.devicePixelRatio || 1, 2);
        canvasEl.width = Math.round(viewWidth * dpr);
        canvasEl.height = Math.round(viewHeight * dpr);
        fallbackCtx = canvasEl.getContext('2d');
      }

      rebuildGraph(true);

      // Sync objects with intime_server (1h idle debounce on server) & pull completed gemini-embedding-2 vectors
      void syncWithServerAndRefresh();
      syncInterval = setInterval(() => {
        if (!disposed) {
          void syncWithServerAndRefresh();
        }
      }, 30000);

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
      if (syncInterval) clearInterval(syncInterval);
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
    auraGfx = null;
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

  <!-- Crisp Screen-Space Project Icons & Obsidian Collision-Free LOD Labels -->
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

  <!-- Interactive Semantic Edge Card ("Схожість: 89%" + "Закріпити зв'язок") -->
  {#if selectedSemanticEdge}
    <div
      class="absolute bottom-28 md:bottom-16 left-3 z-20 max-w-sm rounded-[14px] bg-[#161619]/95 border border-[var(--accent)]/50 p-3 shadow-2xl backdrop-blur-md flex flex-col gap-2"
    >
      <div class="flex items-center justify-between gap-2">
        <span class="text-[11.5px] font-semibold text-[var(--accent)]">
          {i18n.t('graph.similarity_pct', { pct: Math.round(selectedSemanticEdge.similarity * 100) })}
        </span>
        <span class="text-[10px] font-mono-num text-[var(--text-secondary)]">
          {selectedSemanticEdge.model}
        </span>
        <button
          type="button"
          onclick={() => {
            selectedSemanticEdge = null;
            dirtyDraw = true;
          }}
          class="text-[var(--text-secondary)] hover:text-white"
          aria-label={i18n.t('common.close')}
        >
          <UI_ICONS.X size={13} />
        </button>
      </div>
      <p class="text-xs text-[var(--text-primary)] leading-snug">
        {selectedSemanticEdge.sourceTitle} ↔ {selectedSemanticEdge.targetTitle}
      </p>
      <button
        type="button"
        onclick={() => void pinSelectedSemanticEdge()}
        class="self-start inline-flex items-center gap-1.5 rounded-[9px] bg-[var(--accent)] text-[var(--on-accent)] px-3 py-1 text-xs font-semibold hover:brightness-110 transition-all"
      >
        <UI_ICONS.Pin size={12} />
        <span>{i18n.t('graph.pin_semantic_edge')}</span>
      </button>
    </div>
  {/if}

  <!-- Bottom-left Graph Controls, Stats & Live Similarity Threshold Slider -->
  <div
    class="absolute bottom-16 md:bottom-4 left-3 z-10 flex flex-wrap items-center gap-2 max-w-[82vw]"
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

    {#if graphSettingsStore.showSemanticLinks}
      <label
        class="flex items-center gap-2 rounded-full bg-[#141414]/88 border border-[var(--border-default)] px-3 py-1 text-[11px] backdrop-blur-sm"
        title={i18n.t('graph.similarity_threshold')}
      >
        <span class="text-[var(--text-secondary)] hidden md:inline">{i18n.t('graph.similarity_threshold')}</span>
        <input
          type="range"
          min="0.70"
          max="0.95"
          step="0.01"
          bind:value={graphSettingsStore.similarityThreshold}
          oninput={() => graphSettingsStore.save()}
          class="w-20 accent-[var(--accent)] h-1"
        />
        <span class="font-mono-num text-[var(--accent)] w-8 text-right">
          {graphSettingsStore.similarityThreshold.toFixed(2)}
        </span>
      </label>
    {/if}

    {#if serverStatus}
      <button
        type="button"
        onclick={() => void syncWithServerAndRefresh()}
        title={serverStatus.online ? i18n.t('graph.server_sync') : i18n.t('graph.server_offline')}
        class="hidden md:inline-flex items-center gap-1.5 rounded-full bg-[#141414]/85 border border-[var(--border-default)] hover:border-[var(--accent)] px-2.5 py-1 text-[10.5px] font-mono-num text-[var(--text-secondary)] backdrop-blur-sm transition-colors"
      >
        <span
          class="h-1.5 w-1.5 rounded-full {serverStatus.online ? 'bg-[#6BD968]' : 'bg-[#6E6E73]'}"
        ></span>
        <span>
          {#if serverStatus.online}
            {serverStatus.embeddedCount}/{serverStatus.totalObjects}{serverStatus.pendingCount > 0
              ? ` · ⏳${serverStatus.pendingCount}`
              : ''}
          {:else}
            {i18n.t('graph.server_offline')}
          {/if}
        </span>
        <UI_ICONS.RefreshCw size={11} class={syncingServer ? 'animate-spin text-[var(--accent)]' : ''} />
      </button>
    {/if}
  </div>

  {#if isEmptyGraph}
    <div class="pointer-events-none absolute inset-0 flex items-center justify-center p-6">
      <div class="max-w-xs text-center text-sm text-[var(--text-secondary)] rounded-2xl bg-[#121212] border border-[var(--border-default)] px-4 py-3">
        {i18n.t('graph.empty')}
      </div>
    </div>
  {/if}
</div>
