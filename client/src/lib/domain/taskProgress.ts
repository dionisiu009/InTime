export interface SubtaskNode {
  id: string;
  title: string;
  done: boolean;
  expanded?: boolean;
  children?: SubtaskNode[];
}

export function normalizeSubtasks(raw: unknown): SubtaskNode[] {
  if (!Array.isArray(raw)) return [];
  const out: SubtaskNode[] = [];
  for (const item of raw) {
    if (typeof item !== 'object' || item === null) continue;
    const obj = item as Record<string, unknown>;
    if (typeof obj.id !== 'string' || typeof obj.title !== 'string') continue;
    const children = normalizeSubtasks(obj.children);
    out.push({
      id: obj.id,
      title: obj.title,
      done: Boolean(obj.done),
      expanded: obj.expanded === undefined ? true : Boolean(obj.expanded),
      children,
    });
  }
  return out;
}

export function countSubtasks(nodes: SubtaskNode[]): { done: number; total: number } {
  let done = 0;
  let total = 0;
  for (const n of nodes) {
    total += 1;
    if (n.done) done += 1;
    if (n.children && n.children.length > 0) {
      const sub = countSubtasks(n.children);
      done += sub.done;
      total += sub.total;
    }
  }
  return { done, total };
}

export function toggleSubtaskInTree(nodes: SubtaskNode[], id: string): SubtaskNode[] {
  return nodes.map((n) => {
    const nextChildren = n.children ? toggleSubtaskInTree(n.children, id) : [];
    if (n.id === id) {
      return { ...n, done: !n.done, children: nextChildren };
    }
    return { ...n, children: nextChildren };
  });
}

export function renameSubtaskInTree(nodes: SubtaskNode[], id: string, title: string): SubtaskNode[] {
  return nodes.map((n) => {
    const nextChildren = n.children ? renameSubtaskInTree(n.children, id, title) : [];
    if (n.id === id) {
      return { ...n, title, children: nextChildren };
    }
    return { ...n, children: nextChildren };
  });
}

export function toggleExpandInTree(nodes: SubtaskNode[], id: string): SubtaskNode[] {
  return nodes.map((n) => {
    const nextChildren = n.children ? toggleExpandInTree(n.children, id) : [];
    if (n.id === id) {
      return { ...n, expanded: !(n.expanded ?? true), children: nextChildren };
    }
    return { ...n, children: nextChildren };
  });
}

export function removeSubtaskInTree(nodes: SubtaskNode[], id: string): SubtaskNode[] {
  const out: SubtaskNode[] = [];
  for (const n of nodes) {
    if (n.id === id) continue;
    out.push({
      ...n,
      children: n.children ? removeSubtaskInTree(n.children, id) : [],
    });
  }
  return out;
}

function containsId(node: SubtaskNode, targetId: string): boolean {
  if (node.id === targetId) return true;
  return (node.children ?? []).some((c) => containsId(c, targetId));
}

function extractNode(
  nodes: SubtaskNode[],
  id: string,
): { extracted: SubtaskNode | null; rest: SubtaskNode[] } {
  let extracted: SubtaskNode | null = null;
  const rest: SubtaskNode[] = [];
  for (const n of nodes) {
    if (n.id === id) {
      extracted = { ...n, children: n.children ?? [] };
      continue;
    }
    const sub = extractNode(n.children ?? [], id);
    if (sub.extracted) extracted = sub.extracted;
    rest.push({ ...n, children: sub.rest });
  }
  return { extracted, rest };
}

function insertRelative(
  nodes: SubtaskNode[],
  targetId: string,
  nodeToInsert: SubtaskNode,
  position: 'before' | 'inside' | 'after',
): SubtaskNode[] {
  const out: SubtaskNode[] = [];
  for (const n of nodes) {
    if (n.id === targetId) {
      if (position === 'before') {
        out.push(nodeToInsert, n);
      } else if (position === 'after') {
        out.push(n, nodeToInsert);
      } else {
        out.push({
          ...n,
          expanded: true,
          children: [...(n.children ?? []), nodeToInsert],
        });
      }
      continue;
    }
    out.push({
      ...n,
      children: insertRelative(n.children ?? [], targetId, nodeToInsert, position),
    });
  }
  return out;
}

export function moveSubtaskInTree(
  nodes: SubtaskNode[],
  draggedId: string,
  targetId: string,
  position: 'before' | 'inside' | 'after',
): SubtaskNode[] {
  if (draggedId === targetId) return nodes;
  const { extracted, rest } = extractNode(nodes, draggedId);
  if (!extracted) return nodes;
  // Prevent dropping a parent into one of its own descendants
  if (containsId(extracted, targetId)) return nodes;
  return insertRelative(rest, targetId, extracted, position);
}

export function moveSubtaskToRootEnd(nodes: SubtaskNode[], draggedId: string): SubtaskNode[] {
  const { extracted, rest } = extractNode(nodes, draggedId);
  if (!extracted) return nodes;
  return [...rest, extracted];
}

export interface ProgressBreakdown {
  totalPct: number | null;
  subtaskPct: number;
  timePct: number;
  subtaskShare: number;
  timeShare: number;
  hasSubtasks: boolean;
  hasPlannedTime: boolean;
  hasBoth: boolean;
}

/**
 * Splits progress cleanly into 50% Subtasks + 50% Focus Time when a task has both.
 * If only subtasks exist, subtasks map 0..100%.
 * If only focus time + planned duration exist with positive focused time, focus maps 0..100%.
 */
export function computeTaskProgress(params: {
  subtasksDone: number;
  subtasksTotal: number;
  focusedMin: number;
  plannedMin: number;
}): ProgressBreakdown {
  const hasSubtasks = params.subtasksTotal > 0;
  const hasPlannedTime = params.plannedMin > 0;
  const subtaskPct = hasSubtasks
    ? Math.min(100, Math.round((params.subtasksDone / params.subtasksTotal) * 100))
    : 0;
  const timePct = hasPlannedTime
    ? Math.min(100, Math.round((params.focusedMin / params.plannedMin) * 100))
    : 0;

  if (hasSubtasks && hasPlannedTime) {
    const subtaskShare = (subtaskPct / 100) * 50;
    const timeShare = (timePct / 100) * 50;
    return {
      totalPct: Math.min(100, Math.round(subtaskShare + timeShare)),
      subtaskPct,
      timePct,
      subtaskShare,
      timeShare,
      hasSubtasks,
      hasPlannedTime,
      hasBoth: true,
    };
  }

  if (hasSubtasks) {
    return {
      totalPct: subtaskPct,
      subtaskPct,
      timePct: 0,
      subtaskShare: subtaskPct,
      timeShare: 0,
      hasSubtasks: true,
      hasPlannedTime: false,
      hasBoth: false,
    };
  }

  if (hasPlannedTime && params.focusedMin > 0) {
    return {
      totalPct: timePct,
      subtaskPct: 0,
      timePct,
      subtaskShare: 0,
      timeShare: timePct,
      hasSubtasks: false,
      hasPlannedTime: true,
      hasBoth: false,
    };
  }

  return {
    totalPct: null,
    subtaskPct: 0,
    timePct: 0,
    subtaskShare: 0,
    timeShare: 0,
    hasSubtasks: false,
    hasPlannedTime,
    hasBoth: false,
  };
}
