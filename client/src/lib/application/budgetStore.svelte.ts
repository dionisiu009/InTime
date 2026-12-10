import type {
  BudgetNodeDto,
  BudgetNodeKind,
  BudgetOverviewDto,
  BudgetProjectSummaryDto,
  ObjectCardDto,
} from '$lib/domain/types';
import { ipc, isTauriRuntime } from '$lib/infrastructure/ipc';
import { appStore } from './appStore.svelte';
import { workspaceStore } from './workspaceStore.svelte';

export type BudgetRangePreset = 'month' | 'last_month' | 'week' | 'all' | 'custom';

export type BudgetSelection =
  | { kind: 'node'; id: string }
  | { kind: 'project'; section: 'income' | 'expense'; project: BudgetProjectSummaryDto };

export function startOfCurrentMonthTs(): number {
  const now = new Date();
  return Math.floor(new Date(now.getFullYear(), now.getMonth(), 1, 0, 0, 0).getTime() / 1000);
}

export function endOfCurrentMonthTs(): number {
  const now = new Date();
  return Math.floor(
    new Date(now.getFullYear(), now.getMonth() + 1, 0, 23, 59, 59).getTime() / 1000,
  );
}

class BudgetStore {
  overview = $state<BudgetOverviewDto | null>(null);
  editMode = $state(false);
  selectedSourceNodeId = $state<string | null>(null);
  selectedSource = $state<BudgetSelection | null>(null);

  rangePreset = $state<BudgetRangePreset>('month');
  rangeStartTs = $state<number | null>(startOfCurrentMonthTs());
  rangeEndTs = $state<number | null>(endOfCurrentMonthTs());

  txModalOpen = $state(false);
  txFromNode = $state<BudgetNodeDto | null>(null);
  txToNode = $state<BudgetNodeDto | null>(null);
  txDefaultProjectId = $state<string | null>(null);
  txFromLabel = $state<string | null>(null);
  txToLabel = $state<string | null>(null);
  txFromIcon = $state<string | null>(null);
  txToIcon = $state<string | null>(null);
  txFromColor = $state<string | null>(null);
  txToColor = $state<string | null>(null);

  nodeModalOpen = $state(false);
  editingNode = $state<BudgetNodeDto | null>(null);
  newNodeKind = $state<BudgetNodeKind>('expense');

  projectPickerOpen = $state(false);
  dateRangeModalOpen = $state(false);

  nodeHistoryNode = $state<BudgetNodeDto | null>(null);
  historyProject = $state<BudgetProjectSummaryDto | null>(null);
  nodeTransactions = $state<ObjectCardDto[]>([]);

  incomeNodes = $derived(
    (this.overview?.nodes ?? []).filter((n) => n.kind === 'income'),
  );
  accountNodes = $derived(
    (this.overview?.nodes ?? []).filter((n) => n.kind === 'account'),
  );
  goalNodes = $derived(
    (this.overview?.nodes ?? []).filter((n) => n.kind === 'goal'),
  );
  debtNode = $derived(
    (this.overview?.nodes ?? []).find((n) => n.kind === 'debt') ?? null,
  );
  expenseNodes = $derived(
    (this.overview?.nodes ?? []).filter((n) => n.kind === 'expense'),
  );
  incomeProjects = $derived(
    (this.overview?.projects ?? []).filter(
      (p) => p.budgetPinned || p.incomeActual > 0 || p.incomePlanned > 0,
    ),
  );
  expenseProjects = $derived(
    (this.overview?.projects ?? []).filter(
      (p) => p.budgetPinned || p.expenseActual > 0 || p.expensePlanned > 0,
    ),
  );

  async load(): Promise<void> {
    if (!isTauriRuntime()) return;
    try {
      this.overview = await ipc.getBudgetOverview(this.rangeStartTs, this.rangeEndTs);
    } catch (err) {
      appStore.showError(err);
    }
  }

  async setDateRange(
    startTs: number | null,
    endTs: number | null,
    preset: BudgetRangePreset,
  ): Promise<void> {
    this.rangeStartTs = startTs;
    this.rangeEndTs = endTs;
    this.rangePreset = preset;
    this.dateRangeModalOpen = false;
    await this.load();
  }

  private clearTxLabels() {
    this.txFromLabel = null;
    this.txToLabel = null;
    this.txFromIcon = null;
    this.txToIcon = null;
    this.txFromColor = null;
    this.txToColor = null;
  }

  private clearSelection() {
    this.selectedSourceNodeId = null;
    this.selectedSource = null;
  }

  openTransactionRoute(fromId: string, toId: string, projectId: string | null = null): void {
    const nodes = this.overview?.nodes ?? [];
    const fromNode = nodes.find((n) => n.id === fromId) ?? null;
    const toNode = nodes.find((n) => n.id === toId) ?? null;
    if (!fromNode || !toNode || fromNode.id === toNode.id) return;
    this.clearTxLabels();
    this.txFromNode = fromNode;
    this.txToNode = toNode;
    this.txDefaultProjectId = projectId;
    this.clearSelection();
    this.txModalOpen = true;
  }

  openProjectTransactionRoute(opts: {
    fromNodeId?: string;
    toNodeId?: string;
    fromProject?: BudgetProjectSummaryDto;
    toProject?: BudgetProjectSummaryDto;
  }): void {
    const nodes = this.overview?.nodes ?? [];
    const sysProjIncome: BudgetNodeDto = {
      id: 'sys-proj-income',
      kind: 'income',
      name: opts.fromProject?.title ?? 'Project',
      icon: opts.fromProject?.icon ?? 'folder',
      color: opts.fromProject?.color ?? '#6BD968',
      targetAmount: 0,
      plannedMonthly: 0,
      actualAmount: 0,
      plannedAmount: 0,
      isSystem: true,
      sortOrder: 998,
    };
    const sysProjExpense: BudgetNodeDto = {
      id: 'sys-proj-expense',
      kind: 'expense',
      name: opts.toProject?.title ?? 'Project',
      icon: opts.toProject?.icon ?? 'folder',
      color: opts.toProject?.color ?? '#EF4444',
      targetAmount: 0,
      plannedMonthly: 0,
      actualAmount: 0,
      plannedAmount: 0,
      isSystem: true,
      sortOrder: 998,
    };

    const fromNode = opts.fromProject
      ? sysProjIncome
      : nodes.find((n) => n.id === opts.fromNodeId) ?? null;
    const toNode = opts.toProject
      ? sysProjExpense
      : nodes.find((n) => n.id === opts.toNodeId) ?? null;
    if (!fromNode || !toNode || fromNode.id === toNode.id) return;

    this.clearTxLabels();
    this.txFromNode = fromNode;
    this.txToNode = toNode;
    const project = opts.fromProject ?? opts.toProject ?? null;
    this.txDefaultProjectId = project?.projectId ?? null;
    if (opts.fromProject) {
      this.txFromLabel = opts.fromProject.title;
      this.txFromIcon = opts.fromProject.icon ?? 'folder';
      this.txFromColor = opts.fromProject.color ?? '#6BD968';
    }
    if (opts.toProject) {
      this.txToLabel = opts.toProject.title;
      this.txToIcon = opts.toProject.icon ?? 'folder';
      this.txToColor = opts.toProject.color ?? '#EF4444';
    }
    this.clearSelection();
    this.txModalOpen = true;
  }

  openStandaloneTransactionModal(projectId: string | null = null): void {
    const nodes = this.overview?.nodes ?? [];
    const acc = nodes.find((n) => n.kind === 'account') ?? nodes[0] ?? null;
    const exp = nodes.find((n) => n.kind === 'expense') ?? nodes[1] ?? null;
    if (!acc || !exp) return;
    this.clearTxLabels();
    this.txFromNode = acc;
    this.txToNode = exp;
    this.txDefaultProjectId = projectId;
    this.txModalOpen = true;
  }

  async submitTransaction(payload: {
    fromNodeId: string;
    toNodeId: string;
    amount: number;
    isPlanned: boolean;
    txDate: number;
    counterpartyName: string | null;
    comment: string | null;
    tagIds: string[];
    projectIds: string[];
  }): Promise<void> {
    try {
      await ipc.createBudgetTransaction({
        ...payload,
        currency: appStore.settings.currency,
      });
      this.txModalOpen = false;
      this.clearTxLabels();
      await Promise.all([this.load(), workspaceStore.refreshMeta(), workspaceStore.refreshActiveFeed()]);
    } catch (err) {
      appStore.showError(err);
    }
  }

  openCreateNode(kind: BudgetNodeKind): void {
    this.editingNode = null;
    this.newNodeKind = kind;
    this.nodeModalOpen = true;
  }

  openEditNode(node: BudgetNodeDto): void {
    this.editingNode = node;
    this.newNodeKind = node.kind;
    this.nodeModalOpen = true;
  }

  async saveNode(data: {
    name: string;
    color: string;
    icon: string;
    targetAmount: number;
    plannedMonthly: number;
  }): Promise<void> {
    try {
      if (this.editingNode) {
        await ipc.updateBudgetNode({
          id: this.editingNode.id,
          name: data.name,
          color: data.color,
          icon: data.icon,
          targetAmount: data.targetAmount,
          plannedMonthly: data.plannedMonthly,
        });
      } else {
        await ipc.createBudgetNode({
          kind: this.newNodeKind,
          name: data.name,
          color: data.color,
          icon: data.icon,
          targetAmount: data.targetAmount,
          plannedMonthly: data.plannedMonthly,
        });
      }
      this.nodeModalOpen = false;
      await this.load();
    } catch (err) {
      appStore.showError(err);
    }
  }

  async deleteNode(id: string): Promise<void> {
    try {
      await ipc.deleteBudgetNode(id);
      await this.load();
    } catch (err) {
      appStore.showError(err);
    }
  }

  async toggleProjectPin(projectId: string, pinned: boolean): Promise<void> {
    try {
      await ipc.toggleBudgetPinnedProject(projectId, pinned);
      await this.load();
    } catch (err) {
      appStore.showError(err);
    }
  }

  async toggleTransactionConfirmed(objectId: string, confirmed: boolean): Promise<void> {
    try {
      await ipc.toggleBudgetTransactionConfirmed(objectId, confirmed);
      await Promise.all([this.load(), workspaceStore.refreshActiveFeed()]);
      if (this.nodeHistoryNode) {
        this.nodeTransactions = await ipc.listNodeTransactions(
          this.nodeHistoryNode.id,
          this.rangeStartTs,
          this.rangeEndTs,
        );
      } else if (this.historyProject) {
        this.nodeTransactions = await ipc.listProjectTransactions(
          this.historyProject.projectId,
          this.rangeStartTs,
          this.rangeEndTs,
        );
      }
    } catch (err) {
      appStore.showError(err);
    }
  }

  async openNodeTransactions(node: BudgetNodeDto): Promise<void> {
    this.historyProject = null;
    this.nodeHistoryNode = node;
    try {
      this.nodeTransactions = await ipc.listNodeTransactions(
        node.id,
        this.rangeStartTs,
        this.rangeEndTs,
      );
    } catch (err) {
      appStore.showError(err);
    }
  }

  async openProjectTransactions(project: BudgetProjectSummaryDto): Promise<void> {
    this.nodeHistoryNode = null;
    this.historyProject = project;
    try {
      this.nodeTransactions = await ipc.listProjectTransactions(
        project.projectId,
        this.rangeStartTs,
        this.rangeEndTs,
      );
    } catch (err) {
      appStore.showError(err);
    }
  }
}

export const budgetStore = new BudgetStore();
