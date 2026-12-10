export interface TimelineInterval {
  key: string;
  start: number;
  end: number;
}

export interface TimelineColumnPlacement {
  col: number;
  colSpan: number;
  totalCols: number;
  leftPct: number;
  widthPct: number;
}

export interface TimelineCluster {
  id: string;
  start: number;
  end: number;
  keys: string[];
}

export interface TimelineLayoutResult {
  placements: Map<string, TimelineColumnPlacement>;
  clusters: TimelineCluster[];
}

interface NormalizedInterval {
  key: string;
  start: number;
  end: number;
}

function layoutClusterGroup(
  cluster: NormalizedInterval[],
  placements: Map<string, TimelineColumnPlacement>,
): TimelineCluster {
  const columns: NormalizedInterval[][] = [];
  const colByKey = new Map<string, number>();

  for (const ev of cluster) {
    let placedCol = -1;
    for (let c = 0; c < columns.length; c++) {
      const colEvents = columns[c];
      const last = colEvents[colEvents.length - 1];
      if (last.end <= ev.start) {
        colEvents.push(ev);
        placedCol = c;
        break;
      }
    }
    if (placedCol === -1) {
      columns.push([ev]);
      placedCol = columns.length - 1;
    }
    colByKey.set(ev.key, placedCol);
  }

  const totalCols = Math.max(1, columns.length);

  for (const ev of cluster) {
    const col = colByKey.get(ev.key) ?? 0;
    let colSpan = 1;
    for (let nextCol = col + 1; nextCol < totalCols; nextCol++) {
      const hasConflict = columns[nextCol].some(
        (other) => Math.max(ev.start, other.start) < Math.min(ev.end, other.end),
      );
      if (hasConflict) break;
      colSpan++;
    }
    placements.set(ev.key, {
      col,
      colSpan,
      totalCols,
      leftPct: (col / totalCols) * 100,
      widthPct: (colSpan / totalCols) * 100,
    });
  }

  let minStart = cluster[0].start;
  let maxEnd = cluster[0].end;
  const keys: string[] = [];
  for (const ev of cluster) {
    if (ev.start < minStart) minStart = ev.start;
    if (ev.end > maxEnd) maxEnd = ev.end;
    keys.push(ev.key);
  }

  return {
    id: keys.join('__'),
    start: minStart,
    end: maxEnd,
    keys,
  };
}

/**
 * Connected-cluster side-by-side column layout with rightward width expansion.
 */
export function computeTimelineLayout(items: TimelineInterval[]): TimelineLayoutResult {
  const placements = new Map<string, TimelineColumnPlacement>();
  const clusters: TimelineCluster[] = [];
  if (items.length === 0) {
    return { placements, clusters };
  }

  const sorted: NormalizedInterval[] = items
    .map((item) => ({
      key: item.key,
      start: item.start,
      end: Math.max(item.start + 5, item.end),
    }))
    .sort((a, b) => a.start - b.start || (b.end - b.start) - (a.end - a.start) || a.key.localeCompare(b.key));

  let currentCluster: NormalizedInterval[] = [];
  let clusterMaxEnd = -Infinity;

  for (const ev of sorted) {
    if (currentCluster.length > 0 && ev.start >= clusterMaxEnd) {
      clusters.push(layoutClusterGroup(currentCluster, placements));
      currentCluster = [];
      clusterMaxEnd = -Infinity;
    }
    currentCluster.push(ev);
    if (ev.end > clusterMaxEnd) {
      clusterMaxEnd = ev.end;
    }
  }

  if (currentCluster.length > 0) {
    clusters.push(layoutClusterGroup(currentCluster, placements));
  }

  return { placements, clusters };
}
