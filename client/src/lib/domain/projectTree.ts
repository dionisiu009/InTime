import type { ProjectDto } from './types';

export interface ProjectTreeNode {
  project: ProjectDto;
  depth: number;
}

/**
 * Flattens projects into depth-first tree order based on `parentProjectId`,
 * preserving relative `sortOrder` within each parent group and guarding against cycles.
 */
export function flattenProjectTree(projects: ProjectDto[]): ProjectTreeNode[] {
  const byId = new Map<string, ProjectDto>();
  for (const p of projects) {
    byId.set(p.id, p);
  }

  const childrenMap = new Map<string, ProjectDto[]>();
  const ROOT_KEY = '__root__';

  for (const p of projects) {
    const parentKey =
      p.parentProjectId && p.parentProjectId !== p.id && byId.has(p.parentProjectId)
        ? p.parentProjectId
        : ROOT_KEY;
    const list = childrenMap.get(parentKey) ?? [];
    list.push(p);
    childrenMap.set(parentKey, list);
  }

  for (const list of childrenMap.values()) {
    list.sort((a, b) => a.sortOrder - b.sortOrder || a.title.localeCompare(b.title));
  }

  const result: ProjectTreeNode[] = [];
  const visited = new Set<string>();

  function visit(parentKey: string, depth: number) {
    const list = childrenMap.get(parentKey);
    if (!list) return;
    for (const proj of list) {
      if (visited.has(proj.id)) continue;
      visited.add(proj.id);
      result.push({ project: proj, depth });
      visit(proj.id, depth + 1);
    }
  }

  visit(ROOT_KEY, 0);

  // Append any disconnected cyclic nodes safely at root depth
  for (const p of projects) {
    if (!visited.has(p.id)) {
      visited.add(p.id);
      result.push({ project: p, depth: 0 });
    }
  }

  return result;
}
