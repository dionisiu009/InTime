const STORAGE_KEY = 'intime.graphSettings.v1';

export interface GraphSettingsSnapshot {
  showInbox: boolean;
  showProjectLinks: boolean;
  showSubprojectLinks: boolean;
  showObjectLinks: boolean;
  showLabels: boolean;
  showCompleted: boolean;
  nodeSize: number;
  fontSize: number;
  labelFadeThreshold: number;
  edgeOpacity: number;
  repulsion: number;
  linkDistance: number;
  centerGravity: number;
}

const DEFAULTS: GraphSettingsSnapshot = {
  showInbox: true,
  showProjectLinks: true,
  showSubprojectLinks: true,
  showObjectLinks: true,
  showLabels: true,
  showCompleted: true,
  nodeSize: 5.5,
  fontSize: 11,
  labelFadeThreshold: 0.7,
  edgeOpacity: 0.32,
  repulsion: 360,
  linkDistance: 88,
  centerGravity: 0.045,
};

function loadInitial(): GraphSettingsSnapshot {
  if (typeof localStorage === 'undefined') return { ...DEFAULTS };
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return { ...DEFAULTS };
    const parsed = JSON.parse(raw) as Partial<GraphSettingsSnapshot>;
    return { ...DEFAULTS, ...parsed };
  } catch {
    return { ...DEFAULTS };
  }
}

class GraphSettingsStore {
  private init = loadInitial();

  searchQuery = $state('');
  showInbox = $state(this.init.showInbox);
  showProjectLinks = $state(this.init.showProjectLinks);
  showSubprojectLinks = $state(this.init.showSubprojectLinks);
  showObjectLinks = $state(this.init.showObjectLinks);
  showLabels = $state(this.init.showLabels);
  showCompleted = $state(this.init.showCompleted);
  nodeSize = $state(this.init.nodeSize);
  fontSize = $state(this.init.fontSize);
  labelFadeThreshold = $state(this.init.labelFadeThreshold);
  edgeOpacity = $state(this.init.edgeOpacity);
  repulsion = $state(this.init.repulsion);
  linkDistance = $state(this.init.linkDistance);
  centerGravity = $state(this.init.centerGravity);

  fitNonce = $state(0);
  restartNonce = $state(0);

  save(): void {
    if (typeof localStorage === 'undefined') return;
    const snap: GraphSettingsSnapshot = {
      showInbox: this.showInbox,
      showProjectLinks: this.showProjectLinks,
      showSubprojectLinks: this.showSubprojectLinks,
      showObjectLinks: this.showObjectLinks,
      showLabels: this.showLabels,
      showCompleted: this.showCompleted,
      nodeSize: this.nodeSize,
      fontSize: this.fontSize,
      labelFadeThreshold: this.labelFadeThreshold,
      edgeOpacity: this.edgeOpacity,
      repulsion: this.repulsion,
      linkDistance: this.linkDistance,
      centerGravity: this.centerGravity,
    };
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(snap));
    } catch {
      // Ignore quota errors
    }
  }

  requestFitView(): void {
    this.fitNonce += 1;
  }

  requestRestart(): void {
    this.restartNonce += 1;
  }

  resetDefaults(): void {
    this.searchQuery = '';
    this.showInbox = DEFAULTS.showInbox;
    this.showProjectLinks = DEFAULTS.showProjectLinks;
    this.showSubprojectLinks = DEFAULTS.showSubprojectLinks;
    this.showObjectLinks = DEFAULTS.showObjectLinks;
    this.showLabels = DEFAULTS.showLabels;
    this.showCompleted = DEFAULTS.showCompleted;
    this.nodeSize = DEFAULTS.nodeSize;
    this.fontSize = DEFAULTS.fontSize;
    this.labelFadeThreshold = DEFAULTS.labelFadeThreshold;
    this.edgeOpacity = DEFAULTS.edgeOpacity;
    this.repulsion = DEFAULTS.repulsion;
    this.linkDistance = DEFAULTS.linkDistance;
    this.centerGravity = DEFAULTS.centerGravity;
    this.save();
    this.restartNonce += 1;
  }
}

export const graphSettingsStore = new GraphSettingsStore();
