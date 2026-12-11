import type {
  ObjectCardDto,
  ObjectRelationEdgeDto,
  ObjectType,
  ProjectDto,
  ProjectGravityDto,
  SemanticEdgeDto,
} from './types';
import { deriveDisplayTitle } from './wikiLinks';

export type GraphNodeKind = 'project' | 'object';
export type GraphEdgeKind = 'subproject' | 'project_object' | 'object_relation' | 'semantic';

export interface GraphNode {
  id: string;
  kind: GraphNodeKind;
  entityId: string;
  projectId: string;
  objectType?: ObjectType;
  title: string;
  icon?: string | null;
  color: string;
  colorNum: number;
  completed: boolean;
  degree: number;
  closestProjectId?: string;
  gravityScore: number;
  x: number;
  y: number;
  vx: number;
  vy: number;
  pinned: boolean;
}

export interface GraphEdge {
  id: string;
  source: string;
  target: string;
  sourceIdx: number;
  targetIdx: number;
  kind: GraphEdgeKind;
  crossProject: boolean;
  similarity: number;
  model?: string;
  colorNum: number;
  sourceColorNum: number;
  targetColorNum: number;
}

export interface GraphBuildInput {
  projects: ProjectDto[];
  objects: ObjectCardDto[];
  relations: ObjectRelationEdgeDto[];
  semanticEdges: SemanticEdgeDto[];
  projectGravities: ProjectGravityDto[];
  inboxLabel: string;
  typeLabels: Record<string, string>;
  showInbox: boolean;
  showCompleted: boolean;
  showProjectLinks: boolean;
  showSubprojectLinks: boolean;
  showObjectLinks: boolean;
  showSemanticLinks: boolean;
  similarityThreshold: number;
}

export interface PhysicsParams {
  repulsion: number;
  linkDistance: number;
  centerGravity: number;
  goalGravityMode?: boolean;
}

const DEFAULT_PROJECT_COLOR = '#FF7A00';
const INBOX_COLOR = '#8E8E93';

export function parseHexColor(hex: string | null | undefined, fallback = 0x8e8e93): number {
  if (!hex) return fallback;
  const cleaned = hex.trim();
  if (!cleaned.startsWith('#')) return fallback;
  let body = cleaned.slice(1);
  if (body.length === 3) {
    body = body[0] + body[0] + body[1] + body[1] + body[2] + body[2];
  }
  if (!/^[0-9a-fA-F]{6}$/.test(body)) return fallback;
  return Number.parseInt(body, 16);
}

function hashSeed(str: string): number {
  let h = 2166136261;
  for (let i = 0; i < str.length; i++) {
    h ^= str.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return (h >>> 0) / 4294967296;
}

export class GraphSimulation {
  nodes: GraphNode[] = [];
  edges: GraphEdge[] = [];
  adjacency: Map<string, Set<string>> = new Map();
  semanticNeighbors: Map<string, Array<{ neighborId: string; similarity: number; edgeIdx: number }>> =
    new Map();
  nodeById: Map<string, GraphNode> = new Map();
  projectCount = 0;
  objectCount = 0;
  alpha = 1.0;

  rebuild(input: GraphBuildInput, preservePositions = true): void {
    const prevPos = new Map<string, { x: number; y: number }>();
    if (preservePositions) {
      for (const n of this.nodes) {
        prevPos.set(n.id, { x: n.x, y: n.y });
      }
    }

    const projectMap = new Map<string, ProjectDto>();
    for (const p of input.projects) {
      projectMap.set(p.id, p);
    }

    const gravityMap = new Map<string, ProjectGravityDto>();
    for (const g of input.projectGravities) {
      gravityMap.set(g.objectId, g);
    }

    const filteredObjects = input.objects.filter((obj) => {
      const pid = obj.projectId || 'inbox';
      if (!input.showInbox && pid === 'inbox') return false;
      if (!input.showCompleted && obj.type === 'task' && obj.task?.status === 'done') return false;
      return true;
    });

    const hasInboxObjects =
      input.showInbox && filteredObjects.some((obj) => (obj.projectId || 'inbox') === 'inbox');

    const nextNodes: GraphNode[] = [];
    const nextNodeById = new Map<string, GraphNode>();

    const totalHubs = input.projects.length + (hasInboxObjects ? 1 : 0);
    const hubRingRadius = totalHubs <= 1 ? 0 : Math.max(150, 95 * Math.sqrt(totalHubs));

    input.projects.forEach((p, idx) => {
      const id = `proj:${p.id}`;
      const color = p.color || DEFAULT_PROJECT_COLOR;
      const colorNum = parseHexColor(color, 0xff7a00);
      const old = prevPos.get(id);
      const angle = (idx / Math.max(1, totalHubs)) * Math.PI * 2 - Math.PI / 2;
      const x = old ? old.x : Math.cos(angle) * hubRingRadius;
      const y = old ? old.y : Math.sin(angle) * hubRingRadius;

      const node: GraphNode = {
        id,
        kind: 'project',
        entityId: p.id,
        projectId: p.id,
        title: p.title,
        icon: p.icon ?? 'folder',
        color,
        colorNum,
        completed: false,
        degree: 0,
        gravityScore: 1,
        x,
        y,
        vx: 0,
        vy: 0,
        pinned: false,
      };
      nextNodes.push(node);
      nextNodeById.set(id, node);
    });

    if (hasInboxObjects) {
      const id = 'proj:inbox';
      const old = prevPos.get(id);
      const angle = ((totalHubs - 1) / Math.max(1, totalHubs)) * Math.PI * 2 - Math.PI / 2;
      const node: GraphNode = {
        id,
        kind: 'project',
        entityId: 'inbox',
        projectId: 'inbox',
        title: input.inboxLabel,
        icon: 'inbox',
        color: INBOX_COLOR,
        colorNum: parseHexColor(INBOX_COLOR, 0x8e8e93),
        completed: false,
        degree: 0,
        gravityScore: 1,
        x: old ? old.x : Math.cos(angle) * hubRingRadius,
        y: old ? old.y : Math.sin(angle) * hubRingRadius,
        vx: 0,
        vy: 0,
        pinned: false,
      };
      nextNodes.push(node);
      nextNodeById.set(id, node);
    }

    const clusterCounter = new Map<string, number>();

    for (const obj of filteredObjects) {
      const pid = obj.projectId || 'inbox';
      const proj = projectMap.get(pid);
      const projNode = nextNodeById.get(`proj:${pid}`);
      const color = pid === 'inbox' ? INBOX_COLOR : proj?.color || DEFAULT_PROJECT_COLOR;
      const colorNum = parseHexColor(color, 0x8e8e93);

      const id = `obj:${obj.id}`;
      const old = prevPos.get(id);
      const cIdx = clusterCounter.get(pid) ?? 0;
      clusterCounter.set(pid, cIdx + 1);

      let x: number;
      let y: number;
      if (old) {
        x = old.x;
        y = old.y;
      } else {
        const baseX = projNode ? projNode.x : 0;
        const baseY = projNode ? projNode.y : 0;
        const theta = cIdx * 2.3999632 + hashSeed(obj.id) * 0.6;
        const r = 46 + 14 * Math.sqrt(cIdx + 1);
        x = baseX + Math.cos(theta) * r;
        y = baseY + Math.sin(theta) * r;
      }

      const grav = gravityMap.get(obj.id);
      const displayTitle = deriveDisplayTitle(obj, input.typeLabels[obj.type] ?? obj.type, 4);

      const node: GraphNode = {
        id,
        kind: 'object',
        entityId: obj.id,
        projectId: pid,
        objectType: obj.type,
        title: displayTitle,
        color,
        colorNum,
        completed: obj.type === 'task' && obj.task?.status === 'done',
        degree: 0,
        closestProjectId: grav?.projectId,
        gravityScore: grav?.similarity ?? 0.5,
        x,
        y,
        vx: 0,
        vy: 0,
        pinned: false,
      };
      nextNodes.push(node);
      nextNodeById.set(id, node);
    }

    const indexById = new Map<string, number>();
    nextNodes.forEach((n, idx) => indexById.set(n.id, idx));

    const nextEdges: GraphEdge[] = [];
    const seenEdgeKeys = new Set<string>();
    const seenStructuralPairs = new Set<string>();
    const nextAdjacency = new Map<string, Set<string>>();
    const nextSemNeighbors = new Map<
      string,
      Array<{ neighborId: string; similarity: number; edgeIdx: number }>
    >();

    const addAdj = (a: string, b: string) => {
      let sa = nextAdjacency.get(a);
      if (!sa) {
        sa = new Set();
        nextAdjacency.set(a, sa);
      }
      sa.add(b);
      let sb = nextAdjacency.get(b);
      if (!sb) {
        sb = new Set();
        nextAdjacency.set(b, sb);
      }
      sb.add(a);
    };

    const pushEdge = (
      aId: string,
      bId: string,
      kind: GraphEdgeKind,
      crossProject: boolean,
      similarity = 1.0,
      model?: string,
    ): number | null => {
      if (aId === bId) return null;
      const aIdx = indexById.get(aId);
      const bIdx = indexById.get(bId);
      if (aIdx === undefined || bIdx === undefined) return null;
      const pairKey = aId < bId ? `${aId}|${bId}` : `${bId}|${aId}`;
      const key = `${kind}:${pairKey}`;
      if (seenEdgeKeys.has(key)) return null;
      if (kind !== 'semantic') {
        seenStructuralPairs.add(pairKey);
      } else if (seenStructuralPairs.has(pairKey)) {
        return null;
      }
      seenEdgeKeys.add(key);

      const aNode = nextNodes[aIdx];
      const bNode = nextNodes[bIdx];
      aNode.degree += 1;
      bNode.degree += 1;
      addAdj(aId, bId);

      const edgeIdx = nextEdges.length;
      nextEdges.push({
        id: key,
        source: aId,
        target: bId,
        sourceIdx: aIdx,
        targetIdx: bIdx,
        kind,
        crossProject,
        similarity,
        model,
        colorNum: aNode.colorNum,
        sourceColorNum: aNode.colorNum,
        targetColorNum: bNode.colorNum,
      });
      return edgeIdx;
    };

    // 1. Subproject hierarchy links
    if (input.showSubprojectLinks) {
      for (const p of input.projects) {
        if (p.parentProjectId && projectMap.has(p.parentProjectId)) {
          pushEdge(`proj:${p.parentProjectId}`, `proj:${p.id}`, 'subproject', true);
        }
      }
    }

    // 2. Project -> Child Object dot links
    if (input.showProjectLinks) {
      for (const obj of filteredObjects) {
        const pid = obj.projectId || 'inbox';
        const projNodeId = `proj:${pid}`;
        const objNodeId = `obj:${obj.id}`;
        if (nextNodeById.has(projNodeId) && nextNodeById.has(objNodeId)) {
          pushEdge(projNodeId, objNodeId, 'project_object', false);
        }
      }
    }

    // 3. Explicit Object <-> Object M:N links
    if (input.showObjectLinks) {
      for (const rel of input.relations) {
        const aId = `obj:${rel.parentId}`;
        const bId = `obj:${rel.childId}`;
        const aNode = nextNodeById.get(aId);
        const bNode = nextNodeById.get(bId);
        if (aNode && bNode) {
          pushEdge(aId, bId, 'object_relation', aNode.projectId !== bNode.projectId);
        }
      }
    }

    // 4. Latent AI Semantic Links (gemini-embedding-2 / local-semantic-768)
    if (input.showSemanticLinks) {
      for (const se of input.semanticEdges) {
        if (se.similarity < input.similarityThreshold) continue;
        const aId = `obj:${se.sourceId}`;
        const bId = `obj:${se.targetId}`;
        const aNode = nextNodeById.get(aId);
        const bNode = nextNodeById.get(bId);
        if (aNode && bNode) {
          const edgeIdx = pushEdge(
            aId,
            bId,
            'semantic',
            aNode.projectId !== bNode.projectId,
            se.similarity,
            se.model,
          );
          if (edgeIdx !== null) {
            const listA = nextSemNeighbors.get(aId) ?? [];
            listA.push({ neighborId: bId, similarity: se.similarity, edgeIdx });
            nextSemNeighbors.set(aId, listA);

            const listB = nextSemNeighbors.get(bId) ?? [];
            listB.push({ neighborId: aId, similarity: se.similarity, edgeIdx });
            nextSemNeighbors.set(bId, listB);
          }
        }
      }
      for (const list of nextSemNeighbors.values()) {
        list.sort((x, y) => y.similarity - x.similarity);
      }
    }

    this.nodes = nextNodes;
    this.edges = nextEdges;
    this.nodeById = nextNodeById;
    this.adjacency = nextAdjacency;
    this.semanticNeighbors = nextSemNeighbors;
    this.projectCount = totalHubs;
    this.objectCount = filteredObjects.length;

    if (!preservePositions || prevPos.size === 0) {
      this.alpha = 1.0;
    } else if (prevPos.size !== nextNodes.length) {
      this.alpha = Math.max(this.alpha, 0.45);
    }
  }

  reheat(minAlpha = 0.7): void {
    if (this.alpha < minAlpha) {
      this.alpha = minAlpha;
    }
  }

  step(params: PhysicsParams): number {
    const nodes = this.nodes;
    const nLen = nodes.length;
    if (nLen === 0) {
      this.alpha = 0;
      return 0;
    }

    const alpha = Math.max(this.alpha, 0.01);
    const repulsion = params.repulsion;
    const linkDist = params.linkDistance;
    const gravity = params.centerGravity;
    const goalGravity = Boolean(params.goalGravityMode);

    // 1. Pairwise Coulomb repulsion
    for (let i = 0; i < nLen; i++) {
      const a = nodes[i];
      const aWeight = a.kind === 'project' ? 2.6 : 1.0;
      for (let j = i + 1; j < nLen; j++) {
        const b = nodes[j];
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let distSq = dx * dx + dy * dy;
        if (distSq < 1) {
          dx = (j - i) * 0.01 + 0.1;
          dy = 0.1;
          distSq = dx * dx + dy * dy;
        }
        if (nLen > 600 && distSq > 420_000 && a.kind === 'object' && b.kind === 'object') {
          continue;
        }
        const bWeight = b.kind === 'project' ? 2.6 : 1.0;
        const clampedSq = distSq < 64 ? 64 : distSq;
        const dist = Math.sqrt(clampedSq);
        const f = ((repulsion * aWeight * bWeight) / clampedSq) * alpha;
        const fx = (dx / dist) * f;
        const fy = (dy / dist) * f;
        if (!a.pinned) {
          a.vx -= fx / (a.kind === 'project' ? 2.2 : 1);
          a.vy -= fy / (a.kind === 'project' ? 2.2 : 1);
        }
        if (!b.pinned) {
          b.vx += fx / (b.kind === 'project' ? 2.2 : 1);
          b.vy += fy / (b.kind === 'project' ? 2.2 : 1);
        }
      }
    }

    // 2. Spring attraction along edges
    const edges = this.edges;
    for (let i = 0; i < edges.length; i++) {
      const e = edges[i];
      const a = nodes[e.sourceIdx];
      const b = nodes[e.targetIdx];
      const dx = b.x - a.x;
      const dy = b.y - a.y;
      const dist = Math.sqrt(dx * dx + dy * dy) || 0.001;

      let targetLen = linkDist;
      let stiffness = 0.12;
      if (e.kind === 'project_object') {
        targetLen = linkDist * (goalGravity ? 0.95 : 0.78);
        stiffness = goalGravity ? 0.08 : 0.15;
      } else if (e.kind === 'subproject') {
        targetLen = linkDist * 1.45;
        stiffness = 0.11;
      } else if (e.kind === 'semantic') {
        targetLen = linkDist * 1.35;
        stiffness = 0.028 * e.similarity;
      } else if (e.crossProject) {
        targetLen = linkDist * 1.55;
        stiffness = 0.055;
      } else {
        targetLen = linkDist * 0.92;
        stiffness = 0.1;
      }

      const displacement = dist - targetLen;
      const f = displacement * stiffness * alpha;
      const fx = (dx / dist) * f;
      const fy = (dy / dist) * f;
      const aMass = a.kind === 'project' ? 2.2 : 1;
      const bMass = b.kind === 'project' ? 2.2 : 1;
      if (!a.pinned) {
        a.vx += fx / aMass;
        a.vy += fy / aMass;
      }
      if (!b.pinned) {
        b.vx -= fx / bMass;
        b.vy -= fy / bMass;
      }
    }

    // 3. Goal Gravity Mode (S_sem pulls relevant objects toward their semantic project hub)
    if (goalGravity) {
      for (let i = 0; i < nLen; i++) {
        const n = nodes[i];
        if (n.kind !== 'object' || n.pinned || !n.closestProjectId) continue;
        const hub = this.nodeById.get(`proj:${n.closestProjectId}`);
        if (!hub) continue;
        const dx = hub.x - n.x;
        const dy = hub.y - n.y;
        const strength = (n.gravityScore > 0.3 ? n.gravityScore * 0.055 : 0.004) * alpha;
        n.vx += dx * strength;
        n.vy += dy * strength;
      }
    }

    // 4. Center gravity + damping + velocity cap
    const damping = 0.82;
    const maxSpeed = 18;
    for (let i = 0; i < nLen; i++) {
      const n = nodes[i];
      if (n.pinned) {
        n.vx = 0;
        n.vy = 0;
        continue;
      }
      n.vx = (n.vx - n.x * gravity * alpha) * damping;
      n.vy = (n.vy - n.y * gravity * alpha) * damping;

      const speedSq = n.vx * n.vx + n.vy * n.vy;
      if (speedSq > maxSpeed * maxSpeed) {
        const s = maxSpeed / Math.sqrt(speedSq);
        n.vx *= s;
        n.vy *= s;
      }
      n.x += n.vx;
      n.y += n.vy;
    }

    this.alpha *= 0.985;
    if (this.alpha < 0.008) {
      this.alpha = 0;
    }
    return this.alpha;
  }

  findNodeAt(worldX: number, worldY: number, zoom: number, dotSize: number): GraphNode | null {
    const projHitRadius = Math.max(20, 20 / Math.max(0.65, zoom));
    for (let i = this.nodes.length - 1; i >= 0; i--) {
      const n = this.nodes[i];
      if (n.kind !== 'project') continue;
      const dx = worldX - n.x;
      const dy = worldY - n.y;
      if (dx * dx + dy * dy <= projHitRadius * projHitRadius) {
        return n;
      }
    }

    const dotHitPad = Math.max(9, 10 / Math.max(0.55, zoom));
    let closest: GraphNode | null = null;
    let bestDistSq = Number.POSITIVE_INFINITY;
    for (let i = this.nodes.length - 1; i >= 0; i--) {
      const n = this.nodes[i];
      if (n.kind !== 'object') continue;
      const degBoost = Math.min(2.5, Math.sqrt(n.degree) * 0.7);
      const r = dotSize + degBoost + dotHitPad;
      const dx = worldX - n.x;
      const dy = worldY - n.y;
      const dSq = dx * dx + dy * dy;
      if (dSq <= r * r && dSq < bestDistSq) {
        bestDistSq = dSq;
        closest = n;
      }
    }
    return closest;
  }

  computeBounds(): { minX: number; maxX: number; minY: number; maxY: number } | null {
    if (this.nodes.length === 0) return null;
    let minX = Number.POSITIVE_INFINITY;
    let maxX = Number.NEGATIVE_INFINITY;
    let minY = Number.POSITIVE_INFINITY;
    let maxY = Number.NEGATIVE_INFINITY;
    for (const n of this.nodes) {
      if (n.x < minX) minX = n.x;
      if (n.x > maxX) maxX = n.x;
      if (n.y < minY) minY = n.y;
      if (n.y > maxY) maxY = n.y;
    }
    return { minX, maxX, minY, maxY };
  }
}
