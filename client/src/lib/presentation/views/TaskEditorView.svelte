<script lang="ts">
  import { onDestroy } from 'svelte';
  import type {
    BudgetNodeDto,
    EnergyKind,
    ObjectCardDto,
    ObjectRelationsDto,
    ProjectLinkEntry,
  } from '$lib/domain/types';
  import { appStore } from '$lib/application/appStore.svelte';
  import { budgetStore } from '$lib/application/budgetStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { formatScheduledRange, formatZoneDate, getPriorityTitleClass } from '$lib/domain/dateColors';
  import {
    calculateEnergy,
    formatEnergyDisplay,
    getEnergyMeta,
  } from '$lib/domain/energyLevels';
  import { countMentionsOfTarget, parseWikiLinkMentions } from '$lib/domain/wikiLinks';
  import { i18n } from '$lib/i18n/index.svelte';
  import { getDefaultTypeColor, UI_ICONS } from '$lib/infrastructure/icons';
  import { getFileStreamUrl, ipc, isTauriRuntime } from '$lib/infrastructure/ipc';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';
  import EnergyIcon from '$lib/presentation/common/EnergyIcon.svelte';
  import NoteRichEditor from '$lib/presentation/common/NoteRichEditor.svelte';
  import ObjectRelationsSection from '$lib/presentation/common/ObjectRelationsSection.svelte';
  import ProjectPickerDropdown from '$lib/presentation/common/ProjectPickerDropdown.svelte';
  import TomatoIcon from '$lib/presentation/common/TomatoIcon.svelte';
  import DurationEnergyModal, {
    type DurationEnergyResult,
  } from '$lib/presentation/modals/DurationEnergyModal.svelte';
  import TagPickerBottomSheet from '$lib/presentation/modals/TagPickerBottomSheet.svelte';
  import DateDurationBottomSheet, {
    type DateDurationResult,
  } from '$lib/presentation/modals/DateDurationBottomSheet.svelte';
  import ImageViewerModal from '$lib/presentation/modals/ImageViewerModal.svelte';
  import TransactionAmountModal from '$lib/presentation/modals/TransactionAmountModal.svelte';
  import FabMenu from '$lib/presentation/shell/FabMenu.svelte';

  import {
    computeTaskProgress,
    countSubtasks,
    moveSubtaskInTree,
    moveSubtaskToRootEnd,
    normalizeSubtasks,
    removeSubtaskInTree,
    renameSubtaskInTree,
    toggleExpandInTree,
    toggleSubtaskInTree,
    type SubtaskNode,
  } from '$lib/domain/taskProgress';
  import { setCompactDragImage } from '$lib/infrastructure/dragGhost';

  interface Props {
    objectId: string;
  }

  let { objectId }: Props = $props();

  let task = $state<ObjectCardDto | null>(null);
  let projectLinks = $state<ProjectLinkEntry[]>([]);
  let relations = $state<ObjectRelationsDto>({ parents: [], children: [] });
  let titleInput = $state('');
  let descInput = $state('');
  let titleEl = $state<HTMLTextAreaElement | null>(null);
  let fileInputEl = $state<HTMLInputElement | null>(null);

  // Non-task inline editable fields
  let linkUrlInput = $state('');
  let personRoleInput = $state('');
  let personHandleInput = $state('');
  let personPhoneInput = $state('');
  let meetingPlatformInput = $state('');
  let meetingParticipantsInput = $state('');
  let bookAuthorInput = $state('');
  let bookPagesReadInput = $state(0);
  let bookPagesTotalInput = $state(250);
  let secretHostInput = $state('');
  let secretVisible = $state(false);
  let voicePlaying = $state(false);
  let fileDragging = $state(false);
  let uploadingFile = $state(false);

  function autoSizeTitle(el: HTMLTextAreaElement) {
    el.style.height = 'auto';
    el.style.height = `${el.scrollHeight}px`;
  }

  let saving = $state(false);
  let showOverflowMenu = $state(false);
  let showPriorityMenu = $state(false);
  let showAccountMenu = $state(false);
  let showDurationModal = $state(false);
  let showTagSheet = $state(false);
  let showDateSheet = $state(false);
  let showImageViewer = $state(false);
  let showTxAmountModal = $state(false);

  let newSubtaskTitle = $state('');
  let addingSubtask = $state(false);
  let editingSubtaskId = $state<string | null>(null);
  let editingSubtaskTitle = $state('');
  let draggedSubtaskId = $state<string | null>(null);
  let dropTarget = $state<{ id: string; pos: 'before' | 'inside' | 'after' } | null>(null);
  let dropToRoot = $state(false);
  let saveTimer: ReturnType<typeof setTimeout> | null = null;

  function focusOnMount(el: HTMLInputElement) {
    queueMicrotask(() => {
      el.focus();
      el.select();
    });
  }

  onDestroy(() => {
    if (saveTimer) clearTimeout(saveTimer);
  });

  function syncLocalInputs(det: ObjectCardDto) {
    titleInput = det.title;
    descInput = det.description;
    const m = det.metadata ?? {};
    linkUrlInput = typeof m.url === 'string' ? m.url : '';
    personRoleInput = typeof m.role === 'string' ? m.role : '';
    personHandleInput = typeof m.handle === 'string' ? m.handle : '';
    personPhoneInput = typeof m.phone === 'string' ? m.phone : '';
    meetingPlatformInput = typeof m.platform === 'string' ? m.platform : '';
    meetingParticipantsInput = Array.isArray(m.participants)
      ? m.participants.join(', ')
      : typeof m.participants === 'string'
        ? m.participants
        : '';
    bookAuthorInput = typeof m.author === 'string' ? m.author : '';
    bookPagesReadInput = typeof m.pagesRead === 'number' ? m.pagesRead : 0;
    bookPagesTotalInput = typeof m.pagesTotal === 'number' ? m.pagesTotal : 250;
    secretHostInput =
      det.secret?.hostOrLogin ?? (typeof m.hostOrLogin === 'string' ? m.hostOrLogin : '');
  }

  async function loadTask(id: string) {
    try {
      const [det, links, rels] = await Promise.all([
        ipc.getObjectDetail(id),
        ipc.listObjectProjects(id),
        ipc.listObjectRelations(id),
      ]);
      if (objectId !== id) return;
      task = det;
      projectLinks = links;
      relations = rels;
      syncLocalInputs(det);
      if (!det.title && titleEl) {
        requestAnimationFrame(() => titleEl?.focus());
      }
    } catch (err) {
      appStore.showError(err);
    }
  }

  $effect(() => {
    const id = objectId;
    if (!id) return;
    if (!budgetStore.overview) {
      void budgetStore.load();
    }
    const cached = workspaceStore.allObjects.find((o) => o.id === id);
    if (cached) {
      task = cached;
      syncLocalInputs(cached);
    } else {
      task = null;
    }
    void loadTask(id);
  });

  async function refreshRelations() {
    if (!task) return;
    try {
      relations = await ipc.listObjectRelations(task.id);
    } catch {
      // ignore transient error
    }
  }

  $effect(() => {
    void titleInput;
    if (titleEl) {
      queueMicrotask(() => {
        if (titleEl) autoSizeTitle(titleEl);
      });
    }
  });

  $effect(() => {
    void workspaceStore.allObjects;
    if (task && appStore.activeModal === null) {
      void refreshRelations();
    }
  });

  const activeProjectId = $derived(
    task && task.projectId && task.projectId !== 'inbox'
      ? task.projectId
      : (projectLinks.find((l) => l.linkStatus === 'active')?.projectId ?? null),
  );
  const currentProjectKey = $derived(activeProjectId ?? 'inbox');
  const existingLinkedIds = $derived([
    ...relations.parents.map((p) => p.id),
    ...relations.children.map((c) => c.id),
  ]);

  const subtasks = $derived.by<SubtaskNode[]>(() => normalizeSubtasks(task?.metadata?.subtasks));
  const subtaskStats = $derived(countSubtasks(subtasks));
  const focusedMin = $derived(
    typeof task?.metadata?.focusedMin === 'number' ? task.metadata.focusedMin : 0,
  );
  const progressBreakdown = $derived(
    computeTaskProgress({
      subtasksDone: subtaskStats.done,
      subtasksTotal: subtaskStats.total,
      focusedMin,
      plannedMin: task?.task?.durationMin ?? (typeof task?.metadata?.durationMin === 'number' ? task.metadata.durationMin : 0),
    }),
  );

  // Duration & Effort work across ALL 12 object types (tasks_ext for tasks, metadata for others)
  const effectiveDurationMin = $derived.by((): number | null => {
    if (task?.task?.durationMin !== undefined && task.task.durationMin !== null) {
      return task.task.durationMin;
    }
    return typeof task?.metadata?.durationMin === 'number' ? task.metadata.durationMin : null;
  });

  const pomoMeta = $derived.by(() => {
    const m = task?.metadata ?? {};
    return {
      mode: m.timerMode === 'stopwatch' ? ('stopwatch' as const) : ('pomodoro' as const),
      pomoCount: typeof m.pomoCount === 'number' ? m.pomoCount : 1,
      pomoCompleted: typeof m.pomoCompleted === 'number' ? m.pomoCompleted : 0,
      pomoLenMin: typeof m.pomoLenMin === 'number' ? m.pomoLenMin : 25,
      shortBreakMin: typeof m.shortBreakMin === 'number' ? m.shortBreakMin : 5,
      shortBreakEvery: typeof m.shortBreakEvery === 'number' ? m.shortBreakEvery : 1,
      longBreakMin: typeof m.longBreakMin === 'number' ? m.longBreakMin : 15,
      longBreakEvery: typeof m.longBreakEvery === 'number' ? m.longBreakEvery : 4,
    };
  });

  const energyKind = $derived.by<EnergyKind>(() => {
    if (task?.task?.energyKind) return task.task.energyKind;
    const mk = task?.metadata?.energyKind;
    if (mk === 'lotus' || mk === 'bolt_1' || mk === 'bolt_2' || mk === 'bolt_3') return mk;
    return 'neutral';
  });
  const energyMeta = $derived(getEnergyMeta(energyKind));
  const displayedEnergyValue = $derived.by(() => {
    if (task?.task && task.task.energyKind === energyKind) {
      return task.task.energyValue;
    }
    if (typeof task?.metadata?.energyValue === 'number') {
      return task.metadata.energyValue;
    }
    return calculateEnergy(effectiveDurationMin ?? 30, energyKind).signed;
  });

  const isReadingObject = $derived(
    task?.type === 'note' || task?.type === 'link' || task?.type === 'book',
  );

  // Unified date display for ALL object types
  const effectiveDeadlineTs = $derived.by<number | null>(() => {
    if (task?.task?.deadlineTs) return task.task.deadlineTs;
    if (task?.transaction?.txDate) return task.transaction.txDate;
    if (typeof task?.metadata?.deadlineTs === 'number') return task.metadata.deadlineTs;
    return null;
  });
  const effectiveStartTs = $derived.by<number | null>(() => {
    if (task?.task?.scheduledStartTs) return task.task.scheduledStartTs;
    if (typeof task?.metadata?.scheduledStartTs === 'number') return task.metadata.scheduledStartTs;
    return null;
  });
  const effectiveEndTs = $derived.by<number | null>(() => {
    if (task?.task?.scheduledEndTs) return task.task.scheduledEndTs;
    if (typeof task?.metadata?.scheduledEndTs === 'number') return task.metadata.scheduledEndTs;
    return null;
  });
  const effectiveAllDay = $derived(
    task?.task ? task.task.isAllDay : Boolean(task?.metadata?.isAllDay),
  );
  const effectiveFixedTime = $derived(
    task?.task ? task.task.hasFixedTime : Boolean(task?.metadata?.hasFixedTime),
  );

  const dateDisplay = $derived.by(() => {
    if (effectiveStartTs && !effectiveAllDay) {
      return formatScheduledRange(effectiveStartTs, effectiveEndTs, false);
    }
    const base = formatZoneDate(effectiveDeadlineTs, task?.type === 'task' || task?.type === 'meeting');
    const rangeEnd = typeof task?.metadata?.rangeEndTs === 'number' ? task.metadata.rangeEndTs : null;
    if (rangeEnd && base.label) {
      const endInfo = formatZoneDate(rangeEnd, effectiveFixedTime);
      if (endInfo.label && endInfo.label !== base.label) {
        return { label: `${base.label} – ${endInfo.label}`, colorClass: base.colorClass };
      }
    }
    return base;
  });

  // File & Image computed properties
  const fileExt = $derived(typeof task?.metadata?.ext === 'string' ? task.metadata.ext : '');
  const fileSizeLabel = $derived(
    typeof task?.metadata?.sizeLabel === 'string' ? task.metadata.sizeLabel : '',
  );
  const isImageFile = $derived.by(() => {
    if (task?.type !== 'file') return false;
    if (Boolean(task.metadata?.isImage)) return true;
    return ['png', 'jpg', 'jpeg', 'webp', 'gif', 'bmp', 'svg', 'avif'].includes(
      fileExt.toLowerCase(),
    );
  });
  const imageSrc = $derived.by<string | null>(() => {
    if (!task || task.type !== 'file') return null;
    if (typeof task.metadata?.previewUrl === 'string' && task.metadata.previewUrl) {
      return task.metadata.previewUrl;
    }
    if (task.fileId) {
      return getFileStreamUrl(task.fileId);
    }
    return null;
  });

  // Transaction Account & Signed Amount computed properties
  const accountNodes = $derived<BudgetNodeDto[]>(
    (budgetStore.overview?.nodes ?? []).filter((n) => n.kind === 'account'),
  );
  const txCurrency = $derived(
    task?.transaction?.currency ?? budgetStore.overview?.currency ?? appStore.settings.currency,
  );
  const txCurrencySymbol = $derived(
    txCurrency === 'UAH' ? '₴' : txCurrency === 'EUR' ? '€' : '$',
  );
  const txAccountNode = $derived.by<BudgetNodeDto | null>(() => {
    const tx = task?.transaction;
    if (!tx) return accountNodes[0] ?? null;
    const candidateId = tx.direction === 'income' ? tx.toNodeId : tx.fromNodeId;
    return (
      accountNodes.find((a) => a.id === candidateId) ??
      accountNodes.find((a) => a.name === (tx.direction === 'income' ? tx.toNodeName : tx.fromNodeName)) ??
      accountNodes[0] ??
      null
    );
  });
  const txSignedAmount = $derived.by(() => {
    const tx = task?.transaction;
    if (!tx || tx.amount === 0) return 0;
    return tx.direction === 'income' ? tx.amount : -tx.amount;
  });

  const priorityColorMap: Record<number, string> = {
    0: '#8E8E93',
    1: '#4B8BFF',
    2: '#FF7A00',
    3: '#EF4444',
  };

  const titlePlaceholder = $derived.by(() => {
    switch (task?.type) {
      case 'note':
        return i18n.t('editor.note_title_placeholder');
      case 'transaction':
        return i18n.t('editor.tx_placeholder');
      case 'file':
        return i18n.t('editor.file_title_placeholder');
      case 'link':
        return i18n.t('editor.link_title_placeholder');
      case 'significant_date':
        return i18n.t('editor.date_title_placeholder');
      default:
        return i18n.t('task_editor.title_placeholder');
    }
  });

  const descPlaceholder = $derived.by(() => {
    switch (task?.type) {
      case 'note':
        return i18n.t('editor.note_desc_placeholder');
      case 'transaction':
        return i18n.t('editor.tx_desc_placeholder');
      case 'file':
        return i18n.t('editor.file_desc_placeholder');
      case 'link':
        return i18n.t('editor.link_desc_placeholder');
      case 'significant_date':
        return i18n.t('editor.date_desc_placeholder');
      default:
        return i18n.t('task_editor.description_placeholder');
    }
  });

  function formatDurationShort(min: number | null | undefined): string {
    if (!min) return '';
    if (min < 60) return `${min}${i18n.t('duration_modal.min_short')}`;
    const h = Math.floor(min / 60);
    const m = min % 60;
    return m === 0
      ? `${h}${i18n.t('duration_modal.hour_short')}`
      : `${h}${i18n.t('duration_modal.hour_short')} ${m}${i18n.t('duration_modal.min_short')}`;
  }

  function formatUnixTs(ts: number): string {
    const locMap: Record<string, string> = { uk: 'uk-UA', ru: 'ru-RU', en: 'en-US' };
    return new Intl.DateTimeFormat(locMap[i18n.locale] ?? 'uk-UA', {
      day: '2-digit',
      month: 'short',
      year: 'numeric',
      hour: '2-digit',
      minute: '2-digit',
    }).format(new Date(ts * 1000));
  }

  async function patchTask(payload: Parameters<typeof workspaceStore.updateObject>[0]) {
    saving = true;
    try {
      const updated = await workspaceStore.updateObject(payload);
      if (updated) task = updated;
    } finally {
      saving = false;
    }
  }

  function scheduleTextSave() {
    if (!task) return;
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => {
      void flushTextSave();
    }, 350);
  }

  async function flushTextSave() {
    if (saveTimer) {
      clearTimeout(saveTimer);
      saveTimer = null;
    }
    if (!task) return;
    const textChanged = titleInput !== task.title || descInput !== task.description;
    if (textChanged) {
      const descWasChanged = descInput !== task.description;
      await patchTask({
        id: task.id,
        title: titleInput,
        description: descInput,
      });
      if (descWasChanged && isTauriRuntime()) {
        const mentions = parseWikiLinkMentions(descInput, workspaceStore.allObjects, task.id);
        await ipc.syncObjectMentions(task.id, [...mentions.keys()]);
        relations = await ipc.listObjectRelations(task.id);
      }
    }
  }

  const childMentionCounts = $derived.by(() => {
    const out: Record<string, number> = {};
    if (!task) return out;
    const mentions = parseWikiLinkMentions(descInput, workspaceStore.allObjects, task.id);
    for (const [targetId, cnt] of mentions.entries()) {
      out[targetId] = cnt;
    }
    return out;
  });

  const parentMentionCounts = $derived.by(() => {
    const out: Record<string, number> = {};
    if (!task) return out;
    const curTarget = { id: task.id, title: titleInput || task.title };
    for (const p of relations.parents) {
      const cnt = countMentionsOfTarget(p.description, curTarget);
      if (cnt > 0) out[p.id] = cnt;
    }
    return out;
  });

  async function saveMetadataPatch(fields: Record<string, unknown>, extraProgress?: number) {
    if (!task) return;
    await patchTask({
      id: task.id,
      ...(extraProgress !== undefined ? { progressPct: extraProgress } : {}),
      metadata: {
        ...(task.metadata ?? {}),
        ...fields,
      },
    });
  }

  async function toggleDone() {
    if (!task) return;
    if (task.type === 'task' && task.task) {
      const next = task.task.status === 'done' ? 'todo' : 'done';
      await workspaceStore.setTaskStatus(task.id, next);
      await loadTask(task.id);
      return;
    }
    if (task.type === 'transaction' && task.transaction) {
      const updated = await ipc.toggleBudgetTransactionConfirmed(
        task.id,
        !task.transaction.confirmed,
      );
      task = updated;
      await Promise.all([
        budgetStore.load(),
        workspaceStore.refreshMeta(),
        workspaceStore.refreshActiveFeed(),
      ]);
    }
  }

  async function assignProject(projectId: string | null) {
    if (!task) return;
    await ipc.setObjectProject(task.id, projectId);
    await Promise.all([
      loadTask(task.id),
      workspaceStore.refreshMeta(),
      workspaceStore.refreshActiveFeed(),
      ...(task.type === 'transaction' ? [budgetStore.load()] : []),
    ]);
  }

  async function setPriority(prio: number) {
    showPriorityMenu = false;
    if (!task) return;
    await patchTask({ id: task.id, priority: prio });
  }

  async function saveDurationEnergy(res: DurationEnergyResult, closeAfter: boolean) {
    if (closeAfter) showDurationModal = false;
    if (!task) return;
    const nextMeta = {
      ...(task.metadata ?? {}),
      durationMin: res.durationMin,
      energyKind: res.energyKind,
      energyValue: res.energyValue,
      timerMode: res.mode,
      pomoCount: res.pomoCount,
      pomoLenMin: res.pomoLenMin,
      shortBreakMin: res.shortBreakMin,
      shortBreakEvery: res.shortBreakEvery,
      longBreakMin: res.longBreakMin,
      longBreakEvery: res.longBreakEvery,
      pomodoroSessions:
        res.mode === 'pomodoro' ? `${pomoMeta.pomoCompleted}/${res.pomoCount}` : undefined,
    };
    const nextProgress = computeTaskProgress({
      subtasksDone: subtaskStats.done,
      subtasksTotal: subtaskStats.total,
      focusedMin,
      plannedMin: res.durationMin,
    });
    const nextEndTs =
      task.task?.scheduledStartTs && !task.task.isAllDay
        ? task.task.scheduledStartTs + res.durationMin * 60
        : undefined;
    await patchTask({
      id: task.id,
      durationMin: res.durationMin,
      scheduledEndTs: nextEndTs,
      energyKind: res.energyKind,
      energyValue: res.energyValue,
      progressPct: task.type === 'task' ? nextProgress.totalPct : task.progressPct ?? undefined,
      metadata: nextMeta,
    });
  }

  async function saveTags(tagIds: string[], closeAfter: boolean) {
    if (closeAfter) showTagSheet = false;
    if (!task) return;
    await patchTask({ id: task.id, tagIds });
  }

  async function saveDateDuration(res: DateDurationResult, closeAfter: boolean) {
    if (closeAfter) showDateSheet = false;
    if (!task) return;
    const nextMeta = {
      ...(task.metadata ?? {}),
      deadlineTs: res.deadlineTs,
      scheduledStartTs: res.scheduledStartTs,
      scheduledEndTs: res.scheduledEndTs,
      isAllDay: res.isAllDay,
      hasFixedTime: res.hasFixedTime,
      rangeEndTs: res.rangeEndTs,
      repeatRule: res.repeatRule,
      timezone: res.timezone,
      timeMode: res.timeMode,
    };
    await patchTask({
      id: task.id,
      deadlineTs: res.deadlineTs,
      scheduledStartTs: res.scheduledStartTs,
      scheduledEndTs: res.scheduledEndTs,
      isAllDay: res.isAllDay,
      hasFixedTime: res.hasFixedTime,
      reminders: res.reminders,
      metadata: nextMeta,
    });
    if (task.type === 'transaction' && txAccountNode && res.deadlineTs) {
      const updated = await ipc.updateBudgetTransaction(
        task.id,
        txAccountNode.id,
        txSignedAmount,
        res.deadlineTs,
        task.transaction?.confirmed ?? true,
      );
      task = updated;
      await budgetStore.load();
    }
  }

  async function updateTransaction(accountId: string, signedAmount: number) {
    if (!task) return;
    saving = true;
    try {
      const updated = await ipc.updateBudgetTransaction(
        task.id,
        accountId,
        signedAmount,
        task.transaction?.txDate ?? null,
        task.transaction?.confirmed ?? true,
      );
      task = updated;
      await Promise.all([
        budgetStore.load(),
        workspaceStore.refreshMeta(),
        workspaceStore.refreshActiveFeed(),
      ]);
    } finally {
      saving = false;
    }
  }

  async function processUploadedFile(file: File) {
    if (!task || uploadingFile) return;
    uploadingFile = true;
    try {
      if (isTauriRuntime()) {
        const buf = await file.arrayBuffer();
        const updated = await ipc.saveObjectFile(
          task.id,
          file.name,
          Array.from(new Uint8Array(buf)),
        );
        task = updated;
        syncLocalInputs(updated);
        await Promise.all([workspaceStore.refreshMeta(), workspaceStore.refreshActiveFeed()]);
      } else {
        const ext = file.name.split('.').pop()?.toLowerCase() ?? '';
        const isImg = file.type.startsWith('image/') || ['png', 'jpg', 'jpeg', 'webp', 'gif', 'svg'].includes(ext);
        const sizeLabel =
          file.size >= 1_048_576
            ? `${(file.size / 1_048_576).toFixed(1)} MB`
            : `${Math.max(1, Math.round(file.size / 1024))} KB`;
        const dataUrl = isImg
          ? await new Promise<string>((resolve) => {
              const r = new FileReader();
              r.onload = () => resolve(String(r.result ?? ''));
              r.readAsDataURL(file);
            })
          : undefined;
        const stem = file.name.includes('.') ? file.name.slice(0, file.name.lastIndexOf('.')) : file.name;
        await patchTask({
          id: task.id,
          title: titleInput.trim() ? titleInput : stem,
          metadata: {
            ...(task.metadata ?? {}),
            ext,
            sizeBytes: file.size,
            sizeLabel,
            isImage: isImg,
            fileMissing: false,
            ...(dataUrl ? { previewUrl: dataUrl } : {}),
          },
        });
        if (!titleInput.trim()) titleInput = stem;
      }
    } catch (err) {
      appStore.showError(err);
    } finally {
      uploadingFile = false;
    }
  }

  async function saveSubtasks(list: SubtaskNode[]) {
    if (!task) return;
    const stats = countSubtasks(list);
    const nextProgress = computeTaskProgress({
      subtasksDone: stats.done,
      subtasksTotal: stats.total,
      focusedMin,
      plannedMin: task.task?.durationMin ?? 0,
    });
    await patchTask({
      id: task.id,
      progressPct: nextProgress.totalPct,
      metadata: {
        ...(task.metadata ?? {}),
        subtasks: list,
        subtasksDone: stats.done,
        subtasksTotal: stats.total,
      },
    });
  }

  async function addSubtask() {
    const clean = newSubtaskTitle.trim();
    if (!clean || !task) return;
    const next: SubtaskNode[] = [
      ...subtasks,
      {
        id: `st-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
        title: clean,
        done: false,
        expanded: true,
        children: [],
      },
    ];
    newSubtaskTitle = '';
    addingSubtask = false;
    await saveSubtasks(next);
  }

  async function toggleSubtask(subId: string) {
    await saveSubtasks(toggleSubtaskInTree(subtasks, subId));
  }

  async function toggleSubtaskExpand(subId: string) {
    await saveSubtasks(toggleExpandInTree(subtasks, subId));
  }

  function startEditSubtask(sub: SubtaskNode) {
    editingSubtaskId = sub.id;
    editingSubtaskTitle = sub.title;
  }

  async function commitEditSubtask(subId: string) {
    const clean = editingSubtaskTitle.trim();
    editingSubtaskId = null;
    if (!clean) return;
    await saveSubtasks(renameSubtaskInTree(subtasks, subId, clean));
  }

  function cancelEditSubtask() {
    editingSubtaskId = null;
  }

  async function removeSubtask(subId: string) {
    await saveSubtasks(removeSubtaskInTree(subtasks, subId));
  }

  function handleSubtaskDragStart(e: DragEvent, sub: SubtaskNode) {
    draggedSubtaskId = sub.id;
    e.dataTransfer?.setData('application/x-intime-subtask', sub.id);
    if (e.dataTransfer) e.dataTransfer.effectAllowed = 'move';
    setCompactDragImage(e, sub.title, '#FF7A00');
  }

  function handleSubtaskDragOver(e: DragEvent, targetId: string) {
    if (!draggedSubtaskId || draggedSubtaskId === targetId) return;
    e.preventDefault();
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const rel = (e.clientY - rect.top) / Math.max(1, rect.height);
    const pos: 'before' | 'inside' | 'after' =
      rel < 0.28 ? 'before' : rel > 0.72 ? 'after' : 'inside';
    dropTarget = { id: targetId, pos };
    dropToRoot = false;
  }

  async function handleSubtaskDrop(e: DragEvent, targetId: string) {
    e.preventDefault();
    const srcId = draggedSubtaskId || e.dataTransfer?.getData('application/x-intime-subtask');
    const pos = dropTarget?.id === targetId ? dropTarget.pos : 'inside';
    draggedSubtaskId = null;
    dropTarget = null;
    dropToRoot = false;
    if (!srcId || srcId === targetId) return;
    await saveSubtasks(moveSubtaskInTree(subtasks, srcId, targetId, pos));
  }

  async function handleDropOnRoot(e: DragEvent) {
    e.preventDefault();
    const srcId = draggedSubtaskId || e.dataTransfer?.getData('application/x-intime-subtask');
    draggedSubtaskId = null;
    dropTarget = null;
    dropToRoot = false;
    if (!srcId) return;
    await saveSubtasks(moveSubtaskToRootEnd(subtasks, srcId));
  }

  async function archiveCurrentTask() {
    if (!task) return;
    showOverflowMenu = false;
    const pids = projectLinks.filter((l) => l.linkStatus === 'active').map((l) => l.projectId);
    if (pids.length > 0) {
      await ipc.archiveObjectLinks(task.id, pids);
      await Promise.all([workspaceStore.refreshMeta(), workspaceStore.refreshActiveFeed()]);
      appStore.showToast(i18n.t('object.archive'));
    }
    workspaceStore.closeTaskEditor();
  }

  async function trashCurrentTask() {
    if (!task) return;
    showOverflowMenu = false;
    const pids = projectLinks.filter((l) => l.linkStatus === 'active').map((l) => l.projectId);
    if (pids.length > 0) {
      await ipc.trashObjectLinks(task.id, pids);
    } else {
      await workspaceStore.deleteObjectFromDevice(task.id);
    }
    await Promise.all([workspaceStore.refreshMeta(), workspaceStore.refreshActiveFeed()]);
    workspaceStore.closeTaskEditor();
  }

  async function unlinkParent(parentObj: ObjectCardDto) {
    if (!task) return;
    await ipc.unlinkObjectRelation(parentObj.id, task.id);
    await refreshRelations();
  }

  async function unlinkChild(childObj: ObjectCardDto) {
    if (!task) return;
    await ipc.unlinkObjectRelation(task.id, childObj.id);
    await refreshRelations();
  }

  function openRelatedObject(obj: ObjectCardDto) {
    void flushTextSave();
    workspaceStore.openObjectEditor(obj.id);
  }
</script>

{#snippet topBarControls(overHero: boolean)}
  <header
    class="h-14 px-3.5 flex items-center justify-between gap-2 shrink-0 {overHero
      ? 'absolute top-0 left-0 right-0 z-20 bg-gradient-to-b from-black/75 via-black/35 to-transparent'
      : ''}"
  >
    <div class="flex items-center gap-2 min-w-0">
      <button
        type="button"
        onclick={async () => {
          await flushTextSave();
          workspaceStore.closeTaskEditor();
        }}
        aria-label={i18n.t('nav.back')}
        class="h-9 w-9 rounded-full bg-[var(--surface-card)]/90 border border-[var(--border-default)] flex items-center justify-center text-[var(--text-primary)] hover:border-[var(--accent)] shrink-0"
      >
        <UI_ICONS.ChevronLeft size={18} />
      </button>

      <!-- Project / Inbox Pill Switcher (strict single-project + hierarchy) -->
      <ProjectPickerDropdown
        projects={workspaceStore.projects}
        selectedProjectId={activeProjectId}
        onSelect={(pid) => void assignProject(pid)}
        triggerVariant="pill"
      />
    </div>

    <!-- Right Controls: Sync Indicator + Overflow Popover (with Object Properties) -->
    <div class="flex items-center gap-2 shrink-0 relative">
      <div
        title={i18n.t('task_editor.sync_synced')}
        class="h-9 w-9 rounded-full bg-[var(--surface-card)]/90 border border-[var(--border-default)] flex items-center justify-center"
      >
        <span
          class="h-2.5 w-2.5 rounded-full transition-colors {saving
            ? 'bg-[#F5B731] animate-pulse'
            : task
              ? 'bg-[#6BD968]'
              : 'bg-[#6E6E73]'}"
        ></span>
      </div>

      <button
        type="button"
        aria-label={i18n.t('common.more')}
        onclick={() => {
          showOverflowMenu = !showOverflowMenu;
        }}
        class="h-9 w-9 rounded-full bg-[var(--surface-card)]/90 border border-[var(--border-default)] flex items-center justify-center text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
      >
        <UI_ICONS.MoreHorizontal size={17} />
      </button>

      {#if showOverflowMenu && task}
        <div class="absolute right-0 top-11 z-40 w-60 rounded-[16px] bg-[var(--surface-popover)] border border-[var(--border-default)] shadow-2xl p-2 flex flex-col gap-1 animate-modal-pop">
          <button
            type="button"
            onclick={() => {
              showOverflowMenu = false;
              if (!task) return;
              appStore.activeModal = {
                kind: 'icon_picker',
                target: 'object',
                targetId: task.id,
                currentIcon: task.customIcon,
                currentColor: task.accentColor,
              };
            }}
            class="w-full px-3 py-2 rounded-[10px] text-left text-[13px] text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)] flex items-center gap-2.5"
          >
            <UI_ICONS.SlidersHorizontal size={14} />
            <span>{i18n.t('icon_picker.title')}</span>
          </button>

          <button
            type="button"
            onclick={async () => {
              showOverflowMenu = false;
              if (task) await workspaceStore.pinEntity('object', task.id);
            }}
            class="w-full px-3 py-2 rounded-[10px] text-left text-[13px] text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)] flex items-center gap-2.5"
          >
            <UI_ICONS.Pin size={14} />
            <span>{i18n.t('nav.pin')}</span>
          </button>

          <button
            type="button"
            onclick={archiveCurrentTask}
            class="w-full px-3 py-2 rounded-[10px] text-left text-[13px] text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)] flex items-center gap-2.5"
          >
            <UI_ICONS.Archive size={14} />
            <span>{i18n.t('object.archive')}</span>
          </button>

          <button
            type="button"
            onclick={trashCurrentTask}
            class="w-full px-3 py-2 rounded-[10px] text-left text-[13px] text-[var(--status-error)] hover:bg-[var(--status-error-tint)] flex items-center gap-2.5"
          >
            <UI_ICONS.Trash2 size={14} />
            <span>{i18n.t('object.trash')}</span>
          </button>

          <!-- Properties block matching project/object inspect style -->
          <div class="mt-1 pt-2 px-3 pb-1 border-t border-[var(--border-default)] flex flex-col gap-1 text-[11.5px]">
            <div class="text-[10.5px] font-semibold uppercase tracking-wider text-[var(--text-secondary)] mb-0.5">
              {i18n.t('task_editor.properties')}
            </div>
            <div class="flex justify-between gap-2">
              <span class="text-[var(--text-secondary)]">{i18n.t('task_editor.prop_created_by')}</span>
              <span class="text-[var(--text-primary)] truncate">@{task.createdBy}</span>
            </div>
            <div class="flex justify-between gap-2">
              <span class="text-[var(--text-secondary)]">{i18n.t('task_editor.prop_created_at')}</span>
              <span class="text-[var(--text-primary)] font-mono-num">{formatUnixTs(task.createdAt)}</span>
            </div>
            <div class="flex justify-between gap-2">
              <span class="text-[var(--text-secondary)]">{i18n.t('task_editor.prop_updated_at')}</span>
              <span class="text-[var(--text-primary)] font-mono-num">{formatUnixTs(task.updatedAt)}</span>
            </div>
            <div class="flex justify-between gap-2">
              <span class="text-[var(--text-secondary)]">{i18n.t('task_editor.prop_platform')}</span>
              <span class="text-[var(--text-primary)]">{task.createdPlatform}</span>
            </div>
          </div>
        </div>
      {/if}
    </div>
  </header>
{/snippet}

<div class="fixed inset-0 z-[55] bg-[var(--bg-base)] flex flex-col">
  <input
    bind:this={fileInputEl}
    type="file"
    class="hidden"
    onchange={(e) => {
      const f = e.currentTarget.files?.[0];
      if (f) void processUploadedFile(f);
      e.currentTarget.value = '';
    }}
  />

  {#if task && task.type === 'file' && isImageFile && imageSrc}
    <!-- Full-bleed Image Hero Banner with Overlaid Header -->
    <div class="relative w-full h-56 sm:h-68 bg-black shrink-0 overflow-hidden">
      {@render topBarControls(true)}
      <button
        type="button"
        onclick={() => (showImageViewer = true)}
        class="w-full h-full block cursor-zoom-in focus:outline-none"
      >
        <img src={imageSrc} alt={titleInput || task.title} class="w-full h-full object-cover" />
      </button>
    </div>
  {:else}
    {@render topBarControls(false)}
  {/if}

  {#if task}
    <div class="flex-1 overflow-y-auto px-4 sm:px-6 pt-3 pb-28 max-w-2xl w-full mx-auto flex flex-col gap-3">
      <!-- File Dropzone when empty File object has no attachment yet -->
      {#if task.type === 'file' && !imageSrc && !task.fileId}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <button
          type="button"
          onclick={() => fileInputEl?.click()}
          ondragover={(e) => {
            e.preventDefault();
            fileDragging = true;
          }}
          ondragleave={() => (fileDragging = false)}
          ondrop={(e) => {
            e.preventDefault();
            fileDragging = false;
            const f = e.dataTransfer?.files?.[0];
            if (f) void processUploadedFile(f);
          }}
          class="w-full rounded-[16px] border border-dashed py-8 flex flex-col items-center justify-center gap-2 transition-colors {fileDragging
            ? 'border-[var(--accent)] bg-[var(--accent-tint)]/30 text-[var(--accent)]'
            : 'border-[#2C2C30] bg-[#0B0B0D] text-[#9A9EA7] hover:border-[#4A4A50] hover:text-white'}"
        >
          <UI_ICONS.Upload size={22} />
          <span class="text-[13px] font-medium">
            {uploadingFile ? '...' : i18n.t('editor.choose_file')}
          </span>
        </button>
      {/if}

      <!-- 1. Leading Checkbox (task/transaction) OR Type Icon (other 10 types) + Date/Size + Reminder + Progress -->
      <div class="flex flex-col gap-1.5">
        <div class="flex items-center justify-between gap-3">
          <div class="flex items-center gap-2.5 min-w-0">
            {#if task.type === 'task'}
              <button
                type="button"
                onclick={() => void toggleDone()}
                aria-label="Toggle task"
                class="h-5 w-5 rounded-[6px] border-[1.8px] flex items-center justify-center shrink-0 transition-colors"
                style="border-color: {task.accentColor ?? 'var(--accent)'}; background-color: {task.task?.status === 'done'
                  ? task.accentColor ?? 'var(--accent)'
                  : 'transparent'};"
              >
                {#if task.task?.status === 'done'}
                  <UI_ICONS.Check size={13} class="text-black" strokeWidth={3} />
                {/if}
              </button>
            {:else if task.type === 'transaction'}
              <button
                type="button"
                onclick={() => void toggleDone()}
                aria-label="Toggle transaction confirmed"
                class="h-5 w-5 rounded-[6px] border-[1.8px] flex items-center justify-center shrink-0 transition-colors"
                style="border-color: {task.accentColor ?? '#6BD968'}; background-color: {task.transaction?.confirmed
                  ? task.accentColor ?? '#6BD968'
                  : 'transparent'};"
              >
                {#if task.transaction?.confirmed}
                  <UI_ICONS.Check size={13} class="text-black" strokeWidth={3} />
                {/if}
              </button>
            {:else}
              {@const typeCol = task.accentColor ?? getDefaultTypeColor(task.type)}
              <span
                class="h-6 w-6 rounded-[7px] inline-flex items-center justify-center shrink-0"
                style="background-color: color-mix(in srgb, {typeCol} 18%, #000); color: {typeCol};"
              >
                <AppIcon name={task.customIcon} fallbackType={task.type} size={14} color={typeCol} />
              </span>
            {/if}

            {#if task.type === 'file' && fileSizeLabel}
              <span class="text-[13.5px] font-mono-num text-[#9A9EA7] shrink-0">
                {fileSizeLabel} ·
              </span>
            {/if}

            <button
              type="button"
              onclick={() => (showDateSheet = true)}
              class="text-[14px] truncate transition-colors {dateDisplay.label
                ? dateDisplay.colorClass
                : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
            >
              {dateDisplay.label ||
                (task.type === 'significant_date'
                  ? i18n.t('editor.date_event_reminder')
                  : i18n.t('task_editor.date_reminder'))}
            </button>

            {#if task.type === 'file' && (task.fileId || imageSrc)}
              <button
                type="button"
                onclick={() => fileInputEl?.click()}
                class="text-[11.5px] text-[#8E8E93] hover:text-[var(--accent)] ml-1 shrink-0"
              >
                <UI_ICONS.Upload size={13} />
              </button>
            {/if}
          </div>

          {#if task.reminders.length > 0}
            <button
              type="button"
              onclick={() => (showDateSheet = true)}
              class="inline-flex items-center gap-1 text-[12px] font-mono-num text-[var(--text-secondary)] shrink-0"
            >
              <UI_ICONS.AlarmClock size={14} />
              <span>{task.reminders.length}</span>
            </button>
          {/if}
        </div>

        {#if (task.type === 'task' && (progressBreakdown.totalPct !== null || task.progressPct !== null)) || (task.type !== 'task' && task.progressPct !== null && task.progressPct > 0)}
          {@const displayPct = Math.min(100, Math.max(0, Math.round((task.type === 'task' ? progressBreakdown.totalPct : null) ?? task.progressPct ?? 0)))}
          <div class="flex items-center gap-2 pl-7">
            <div class="relative flex-1 h-1.5 rounded-full bg-[var(--surface-card)] overflow-hidden">
              {#if task.type === 'task' && progressBreakdown.hasBoth}
                <div
                  class="absolute left-0 top-0 bottom-0 bg-[#FF7A00] transition-all"
                  style="width: {progressBreakdown.subtaskShare}%;"
                ></div>
                <div
                  class="absolute top-0 bottom-0 bg-[#6BD968] transition-all"
                  style="left: 50%; width: {progressBreakdown.timeShare}%;"
                ></div>
                <span
                  aria-hidden="true"
                  class="absolute left-1/2 top-0 bottom-0 w-px bg-black/70 z-10"
                ></span>
              {:else}
                <div
                  class="h-full rounded-full bg-[var(--accent)] transition-all"
                  style="width: {displayPct}%;"
                ></div>
              {/if}
            </div>
            <span class="text-[11.5px] font-mono-num text-[var(--text-secondary)] shrink-0">
              {displayPct}%
            </span>
          </div>
        {/if}
      </div>

      <!-- 2. Parent Objects ("Родительские объекты") Section -->
      <ObjectRelationsSection
        title={i18n.t('relations.parents')}
        items={relations.parents}
        currentProjectId={currentProjectKey}
        mentionCounts={parentMentionCounts}
        onOpenObject={openRelatedObject}
        onUnlink={(p) => void unlinkParent(p)}
      />

      <!-- 3. Transaction Account <-> Signed Amount Row -->
      {#if task.type === 'transaction'}
        <div class="relative flex flex-wrap items-center gap-2 text-[14.5px] py-0.5">
          {#if txSignedAmount > 0}
            <!-- Positive (Income): + Amount ₴ -> [Account Icon] Account Name -->
            <button
              type="button"
              onclick={() => (showTxAmountModal = true)}
              class="font-semibold font-mono-num text-[#6BD968] hover:brightness-115 transition-all"
            >
              + {Math.abs(txSignedAmount).toLocaleString()} {txCurrencySymbol}
            </button>
            <span class="text-[#8E8E93]">→</span>
            <button
              type="button"
              onclick={() => (showAccountMenu = !showAccountMenu)}
              class="inline-flex items-center gap-1.5 font-medium text-[var(--text-primary)] hover:text-[var(--accent)] transition-colors"
            >
              <AppIcon
                name={txAccountNode?.icon ?? 'wallet'}
                size={15}
                color={txAccountNode?.color ?? '#6BD968'}
              />
              <span>{txAccountNode?.name ?? i18n.t('editor.account')}</span>
            </button>
          {:else}
            <!-- Negative (Expense) or Empty (0): [Account Icon] Account Name -> (-) Amount ₴ -->
            <button
              type="button"
              onclick={() => (showAccountMenu = !showAccountMenu)}
              class="inline-flex items-center gap-1.5 font-medium text-[var(--text-primary)] hover:text-[var(--accent)] transition-colors"
            >
              <AppIcon
                name={txAccountNode?.icon ?? 'wallet'}
                size={15}
                color={txAccountNode?.color ?? '#F5B731'}
              />
              <span>{txAccountNode?.name ?? i18n.t('editor.account')}</span>
            </button>
            <span class="text-[#8E8E93]">→</span>
            <button
              type="button"
              onclick={() => (showTxAmountModal = true)}
              class="font-semibold font-mono-num transition-all {txSignedAmount < 0
                ? 'text-[#EF4444] hover:brightness-115'
                : 'text-[#8E8E93] hover:text-white'}"
            >
              {txSignedAmount < 0
                ? `- ${Math.abs(txSignedAmount).toLocaleString()} ${txCurrencySymbol}`
                : `0 ${txCurrencySymbol}`}
            </button>
          {/if}

          {#if showAccountMenu}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div class="fixed inset-0 z-20" onclick={() => (showAccountMenu = false)}></div>
            <div class="absolute left-0 top-8 z-30 w-56 rounded-[14px] bg-[var(--surface-popover)] border border-[var(--border-default)] shadow-xl p-1.5 flex flex-col gap-0.5 animate-modal-pop">
              {#each accountNodes as acc (acc.id)}
                <button
                  type="button"
                  onclick={() => {
                    showAccountMenu = false;
                    void updateTransaction(acc.id, txSignedAmount);
                  }}
                  class="w-full px-3 py-2 rounded-[9px] text-left text-[13px] flex items-center justify-between gap-2 hover:bg-[var(--surface-popover-alt)] {txAccountNode?.id === acc.id
                    ? 'text-[var(--accent)] font-medium'
                    : 'text-[var(--text-primary)]'}"
                >
                  <span class="flex items-center gap-2 min-w-0">
                    <AppIcon name={acc.icon ?? 'wallet'} size={14} color={acc.color ?? '#4B8BFF'} />
                    <span class="truncate">{acc.name}</span>
                  </span>
                  {#if txAccountNode?.id === acc.id}
                    <UI_ICONS.Check size={14} class="text-[var(--accent)] shrink-0" />
                  {/if}
                </button>
              {/each}
            </div>
          {/if}
        </div>
      {/if}

      <!-- 4. Universal Pomo / Reading Time & Effort ("Трудозатратность") Row on ALL 12 objects -->
      <button
        type="button"
        onclick={() => (showDurationModal = true)}
        class="group inline-flex items-center gap-2.5 text-[13px] self-start transition-colors"
      >
        <span
          class="inline-flex items-center gap-1.5 transition-colors {effectiveDurationMin
            ? 'text-[var(--text-primary)] group-hover:text-[var(--accent)]'
            : 'text-[var(--text-secondary)] group-hover:text-[var(--accent)]'}"
        >
          {#if isReadingObject}
            <UI_ICONS.Timer size={15} />
          {:else if pomoMeta.mode === 'pomodoro'}
            <TomatoIcon size={15} />
          {:else}
            <UI_ICONS.Timer size={15} />
          {/if}
          {#if effectiveDurationMin}
            <span class="font-mono-num inline-flex items-center gap-1.5">
              {#if task.type === 'task' && pomoMeta.mode === 'pomodoro'}
                <span>{pomoMeta.pomoCompleted}/{pomoMeta.pomoCount}</span>
                <span>·</span>
                <span>{formatDurationShort(effectiveDurationMin)}</span>
              {:else}
                <span>{formatDurationShort(effectiveDurationMin)}</span>
              {/if}
            </span>
          {:else}
            <span>{isReadingObject ? i18n.t('editor.reading_time') : i18n.t('task_editor.pomo')}</span>
          {/if}
        </span>

        <span class="text-[var(--text-secondary)] group-hover:text-[var(--accent)] transition-colors">·</span>

        <span class="inline-flex items-center gap-1.5">
          {#if energyKind !== 'neutral' || effectiveDurationMin}
            <EnergyIcon kind={energyKind} active size={14} />
            <span class="font-mono-num font-semibold" style="color: {energyMeta.color};">
              {formatEnergyDisplay(displayedEnergyValue)}
            </span>
          {:else}
            <UI_ICONS.Zap size={14} class="text-[var(--text-secondary)] group-hover:text-[var(--accent)] transition-colors" />
            <span class="text-[var(--text-secondary)] group-hover:text-[var(--accent)] transition-colors">{i18n.t('editor.effort')}</span>
          {/if}
        </span>
      </button>

      <!-- 4b. URL Row for Link Objects -->
      {#if task.type === 'link'}
        <div class="flex items-center gap-2 text-[14px]">
          <UI_ICONS.Globe size={15} class="text-[#4B8BFF] shrink-0" />
          <input
            type="url"
            bind:value={linkUrlInput}
            onblur={() => void saveMetadataPatch({ url: linkUrlInput.trim() })}
            onkeydown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault();
                void saveMetadataPatch({ url: linkUrlInput.trim() });
              }
            }}
            placeholder="https://..."
            class="flex-1 min-w-0 bg-transparent text-[#4B8BFF] placeholder:text-[#555] font-mono-num focus:outline-none"
          />
          {#if linkUrlInput.trim().startsWith('http')}
            <a
              href={linkUrlInput.trim()}
              target="_blank"
              rel="noreferrer"
              class="text-[#4B8BFF] hover:brightness-125 p-1 shrink-0"
              aria-label="Open link"
            >
              <UI_ICONS.ArrowUpRight size={16} />
            </a>
          {/if}
        </div>
      {/if}

      <!-- 4c. Clean Inline Controls for Other 6 Types (Habit, Person, Meeting, Voice Note, Book, Secret) -->
      {#if task.type === 'habit' && task.habit}
        {@const weekLabels = i18n.weekDayLabels()}
        <div class="flex flex-wrap items-center justify-between gap-2 py-1">
          <div class="flex items-center gap-1.5">
            {#each task.habit.weekLog as active, idx}
              <button
                type="button"
                onclick={async () => {
                  if (!task) return;
                  const updated = await ipc.toggleHabitDay(task.id, idx);
                  task = updated;
                  await workspaceStore.refreshActiveFeed();
                }}
                class="h-7 px-2 rounded-[8px] text-xs font-medium border transition-colors {active
                  ? 'bg-[#6BD968]/20 border-[#6BD968] text-[#6BD968]'
                  : 'bg-[#121214] border-[#2C2C30] text-[#8E8E93]'}"
              >
                {weekLabels[idx]}
              </button>
            {/each}
          </div>
          <span class="inline-flex items-center gap-1 text-xs font-mono-num text-[#FF7A00]">
            <UI_ICONS.Flame size={13} />
            <span>{task.habit.currentStreak}</span>
          </span>
        </div>
      {:else if task.type === 'person'}
        <div class="grid grid-cols-1 sm:grid-cols-3 gap-2">
          <input
            type="text"
            bind:value={personRoleInput}
            onblur={() => void saveMetadataPatch({ role: personRoleInput.trim() })}
            placeholder={i18n.t('editor.role')}
            class="rounded-[10px] bg-[#121214] border border-[#2C2C30] px-3 py-1.5 text-xs text-white focus:outline-none focus:border-[var(--accent)]"
          />
          <input
            type="text"
            bind:value={personHandleInput}
            onblur={() => void saveMetadataPatch({ handle: personHandleInput.trim() })}
            placeholder={i18n.t('editor.handle')}
            class="rounded-[10px] bg-[#121214] border border-[#2C2C30] px-3 py-1.5 text-xs text-white font-mono-num focus:outline-none focus:border-[var(--accent)]"
          />
          <input
            type="text"
            bind:value={personPhoneInput}
            onblur={() => void saveMetadataPatch({ phone: personPhoneInput.trim() })}
            placeholder="+380..."
            class="rounded-[10px] bg-[#121214] border border-[#2C2C30] px-3 py-1.5 text-xs text-white font-mono-num focus:outline-none focus:border-[var(--accent)]"
          />
        </div>
      {:else if task.type === 'meeting'}
        <div class="grid grid-cols-1 sm:grid-cols-2 gap-2">
          <input
            type="text"
            bind:value={meetingPlatformInput}
            onblur={() => void saveMetadataPatch({ platform: meetingPlatformInput.trim() })}
            placeholder={i18n.t('editor.platform')}
            class="rounded-[10px] bg-[#121214] border border-[#2C2C30] px-3 py-1.5 text-xs text-white focus:outline-none focus:border-[var(--accent)]"
          />
          <input
            type="text"
            bind:value={meetingParticipantsInput}
            onblur={() =>
              void saveMetadataPatch({
                participants: meetingParticipantsInput
                  .split(',')
                  .map((s) => s.trim())
                  .filter(Boolean),
              })}
            placeholder={i18n.t('editor.participants')}
            class="rounded-[10px] bg-[#121214] border border-[#2C2C30] px-3 py-1.5 text-xs text-white focus:outline-none focus:border-[var(--accent)]"
          />
        </div>
      {:else if task.type === 'voice_note'}
        <div class="flex items-center gap-3 rounded-[12px] bg-[#121214] border border-[#2C2C30] px-3 py-2">
          <button
            type="button"
            onclick={() => (voicePlaying = !voicePlaying)}
            class="h-8 w-8 rounded-full bg-[var(--accent-tint)] text-[var(--accent)] flex items-center justify-center shrink-0"
          >
            {#if voicePlaying}
              <UI_ICONS.Pause size={14} />
            {:else}
              <UI_ICONS.Play size={14} />
            {/if}
          </button>
          <div class="flex-1 h-1.5 rounded-full bg-white/10 overflow-hidden">
            <div class="h-full bg-[var(--accent)] {voicePlaying ? 'w-2/3' : 'w-1/4'} transition-all"></div>
          </div>
          <span class="text-xs font-mono-num text-[#8E8E93]">
            {typeof task.metadata?.durationLabel === 'string' ? task.metadata.durationLabel : '00:45'}
          </span>
        </div>
      {:else if task.type === 'book'}
        <div class="flex flex-wrap items-center gap-2">
          <input
            type="text"
            bind:value={bookAuthorInput}
            onblur={() => void saveMetadataPatch({ author: bookAuthorInput.trim() })}
            placeholder={i18n.t('editor.author')}
            class="flex-1 min-w-[140px] rounded-[10px] bg-[#121214] border border-[#2C2C30] px-3 py-1.5 text-xs text-white focus:outline-none focus:border-[var(--accent)]"
          />
          <div class="flex items-center gap-1.5 text-xs font-mono-num text-[#9A9EA7]">
            <input
              type="number"
              min="0"
              bind:value={bookPagesReadInput}
              onchange={() => {
                const pct =
                  bookPagesTotalInput > 0
                    ? Math.min(100, Math.round((bookPagesReadInput / bookPagesTotalInput) * 100))
                    : 0;
                void saveMetadataPatch(
                  { pagesRead: bookPagesReadInput, pagesTotal: bookPagesTotalInput },
                  pct,
                );
              }}
              class="w-16 rounded-[8px] bg-[#121214] border border-[#2C2C30] px-2 py-1 text-white text-center focus:outline-none focus:border-[var(--accent)]"
            />
            <span>/</span>
            <input
              type="number"
              min="1"
              bind:value={bookPagesTotalInput}
              onchange={() => {
                const pct =
                  bookPagesTotalInput > 0
                    ? Math.min(100, Math.round((bookPagesReadInput / bookPagesTotalInput) * 100))
                    : 0;
                void saveMetadataPatch(
                  { pagesRead: bookPagesReadInput, pagesTotal: bookPagesTotalInput },
                  pct,
                );
              }}
              class="w-16 rounded-[8px] bg-[#121214] border border-[#2C2C30] px-2 py-1 text-white text-center focus:outline-none focus:border-[var(--accent)]"
            />
          </div>
        </div>
      {:else if task.type === 'secret'}
        <div class="flex items-center gap-2">
          <input
            type="text"
            bind:value={secretHostInput}
            onblur={() => void saveMetadataPatch({ hostOrLogin: secretHostInput.trim() })}
            placeholder={i18n.t('editor.secret_host')}
            class="flex-1 rounded-[10px] bg-[#121214] border border-[#2C2C30] px-3 py-1.5 text-xs text-white font-mono-num focus:outline-none focus:border-[var(--accent)]"
          />
          <button
            type="button"
            onclick={() => (secretVisible = !secretVisible)}
            class="inline-flex items-center gap-1.5 rounded-[10px] bg-[#121214] border border-[#2C2C30] px-3 py-1.5 text-xs text-[#9A9EA7] hover:text-white"
          >
            {#if secretVisible}
              <UI_ICONS.EyeOff size={13} />
              <span class="font-mono-num">••••••••••••••••</span>
            {:else}
              <UI_ICONS.Eye size={13} />
              <span class="font-mono-num">{task.secret?.maskedPreview ?? '••••••'}</span>
            {/if}
          </button>
        </div>
      {/if}

      <!-- 5. Editable Large Wrapping Title (+ optional DB customIcon before first letter & .ext for File) -->
      <div class="flex items-start gap-2.5">
        {#if task.customIcon}
          <AppIcon
            name={task.customIcon}
            size={22}
            color={task.accentColor ?? energyMeta.color}
            class="mt-1 shrink-0"
          />
        {/if}
        <textarea
          bind:this={titleEl}
          rows={1}
          bind:value={titleInput}
          oninput={(e) => {
            autoSizeTitle(e.currentTarget);
            scheduleTextSave();
          }}
          onkeydown={(e) => {
            if (e.key === 'Enter') {
              e.preventDefault();
              e.currentTarget.blur();
            }
          }}
          onblur={() => void flushTextSave()}
          placeholder={titlePlaceholder}
          class="flex-1 min-w-0 bg-transparent font-headline text-[22px] sm:text-[24px] font-semibold leading-snug break-words resize-none overflow-hidden placeholder:text-[#555] focus:outline-none {getPriorityTitleClass(task.priority)}"
        ></textarea>
        {#if task.type === 'file' && fileExt && !titleInput.endsWith(`.${fileExt}`)}
          <span class="text-[18px] font-mono-num text-[#8E8E93] mt-1 shrink-0">.{fileExt}</span>
        {/if}
      </div>

      <!-- 6. Priority Selector + Tags Row -->
      <div class="relative flex flex-wrap items-center gap-2">
        <button
          type="button"
          onclick={() => (showPriorityMenu = !showPriorityMenu)}
          class="text-[13.5px] font-medium transition-colors"
          style="color: {priorityColorMap[task.priority] ?? '#8E8E93'};"
        >
          {i18n.t(`task.priority.${task.priority}`)}
        </button>

        {#if showPriorityMenu}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class="fixed inset-0 z-20" onclick={() => (showPriorityMenu = false)}></div>
          <div class="absolute left-0 top-7 z-30 w-44 rounded-[14px] bg-[var(--surface-popover)] border border-[var(--border-default)] shadow-xl p-1.5 flex flex-col gap-0.5 animate-modal-pop">
            {#each [3, 2, 1, 0] as p}
              <button
                type="button"
                onclick={() => setPriority(p)}
                class="w-full px-3 py-2 rounded-[9px] text-left text-[13px] font-medium hover:bg-[var(--surface-popover-alt)] flex items-center justify-between"
                style="color: {priorityColorMap[p]};"
              >
                <span>{i18n.t(`task.priority.${p}`)}</span>
                {#if task.priority === p}<UI_ICONS.Check size={14} />{/if}
              </button>
            {/each}
          </div>
        {/if}

        <span class="text-[var(--text-secondary)]">·</span>

        {#each task.tags as tg (tg.id)}
          <button
            type="button"
            onclick={() => (showTagSheet = true)}
            class="inline-flex items-center gap-1 rounded-[8px] px-2 py-0.5 text-[12px] font-medium"
            style="background-color: color-mix(in srgb, {tg.color ?? '#4B8BFF'} 18%, #000); color: {tg.color ?? '#4B8BFF'};"
          >
            <AppIcon name={tg.icon ?? 'tag'} size={11} color={tg.color ?? '#4B8BFF'} />
            <span>{tg.name}</span>
          </button>
        {/each}

        <button
          type="button"
          onclick={() => (showTagSheet = true)}
          class="inline-flex items-center rounded-[8px] bg-[var(--surface-card)] border border-[var(--border-default)] px-2.5 py-0.5 text-[12px] text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:border-[var(--accent)]"
        >
          {i18n.t('task_editor.add_tag')}
        </button>
      </div>

      <!-- 7. Description (Tiptap block editor with [[wiki links]] for Note; clean textarea for other types) -->
      {#if task.type === 'note'}
        <NoteRichEditor
          value={descInput}
          selfId={task.id}
          allObjects={workspaceStore.allObjects}
          placeholder={descPlaceholder}
          onChange={(html) => {
            descInput = html;
            scheduleTextSave();
          }}
          onBlur={(html) => {
            descInput = html;
            void flushTextSave();
          }}
          onOpenLinkedObject={(targetId) => workspaceStore.openObjectEditor(targetId)}
        />
      {:else}
        <textarea
          bind:value={descInput}
          oninput={scheduleTextSave}
          onblur={() => void flushTextSave()}
          rows={3}
          placeholder={descPlaceholder}
          class="w-full bg-transparent text-[14.5px] leading-relaxed text-[var(--text-primary)] placeholder:text-[#555] resize-none focus:outline-none"
        ></textarea>
      {/if}

      <!-- 8. Hierarchical Drag-and-Drop Editable Subtasks Card (Tasks only) -->
      {#snippet subtaskRow(sub: SubtaskNode, depth: number)}
        {@const kids = sub.children ?? []}
        {@const kidStats = kids.length > 0 ? countSubtasks(kids) : null}
        {@const isDropBefore = dropTarget?.id === sub.id && dropTarget?.pos === 'before'}
        {@const isDropInside = dropTarget?.id === sub.id && dropTarget?.pos === 'inside'}
        {@const isDropAfter = dropTarget?.id === sub.id && dropTarget?.pos === 'after'}

        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          draggable={editingSubtaskId !== sub.id}
          ondragstart={(e) => handleSubtaskDragStart(e, sub)}
          ondragend={() => {
            draggedSubtaskId = null;
            dropTarget = null;
            dropToRoot = false;
          }}
          ondragover={(e) => handleSubtaskDragOver(e, sub.id)}
          ondragleave={() => {
            if (dropTarget?.id === sub.id) dropTarget = null;
          }}
          ondrop={(e) => void handleSubtaskDrop(e, sub.id)}
          class="relative flex items-center justify-between gap-2 group rounded-[9px] px-1.5 py-1 transition-colors {isDropInside
            ? 'bg-[var(--accent-tint)]'
            : 'hover:bg-[#1E1E1E]'}"
          style="padding-left: {6 + depth * 22}px;"
        >
          {#if isDropBefore}
            <span class="absolute left-2 right-2 top-0 h-[2px] rounded-full bg-[var(--accent)] pointer-events-none"></span>
          {/if}
          {#if isDropAfter}
            <span class="absolute left-2 right-2 bottom-0 h-[2px] rounded-full bg-[var(--accent)] pointer-events-none"></span>
          {/if}

          <div class="flex items-center gap-2.5 min-w-0 flex-1">
            <button
              type="button"
              onclick={() => void toggleSubtask(sub.id)}
              aria-label="Toggle subtask"
              class="h-4.5 w-4.5 rounded-[5px] border-[1.5px] flex items-center justify-center shrink-0 transition-colors"
              style="border-color: {sub.done ? 'var(--accent)' : '#6E6E73'}; background-color: {sub.done
                ? 'var(--accent)'
                : 'transparent'};"
            >
              {#if sub.done}<UI_ICONS.Check size={11} class="text-black" strokeWidth={3} />{/if}
            </button>

            {#if editingSubtaskId === sub.id}
              <input
                use:focusOnMount
                type="text"
                bind:value={editingSubtaskTitle}
                onblur={() => void commitEditSubtask(sub.id)}
                onkeydown={(e) => {
                  if (e.key === 'Enter') {
                    e.preventDefault();
                    void commitEditSubtask(sub.id);
                  } else if (e.key === 'Escape') {
                    e.preventDefault();
                    cancelEditSubtask();
                  }
                }}
                class="flex-1 min-w-0 bg-transparent text-[13.5px] text-[var(--text-primary)] border-b border-[var(--accent)] py-0.5 focus:outline-none"
              />
            {:else}
              <button
                type="button"
                onclick={() => startEditSubtask(sub)}
                class="min-w-0 flex-1 text-left text-[13.5px] truncate transition-colors cursor-text {sub.done
                  ? 'line-through text-[var(--text-secondary)]'
                  : 'text-[var(--text-primary)] hover:text-white'}"
              >
                {sub.title}
              </button>
            {/if}
          </div>

          <div class="flex items-center gap-1.5 shrink-0">
            {#if kidStats}
              <button
                type="button"
                onclick={() => void toggleSubtaskExpand(sub.id)}
                aria-label={i18n.t('task_editor.subtasks')}
                class="inline-flex items-center gap-1 rounded-[7px] px-1.5 py-0.5 text-[11.5px] font-mono-num text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[#262626] transition-colors"
              >
                <UI_ICONS.ListChecks size={12} />
                <span>{kidStats.done}/{kidStats.total}</span>
                <UI_ICONS.ChevronDown
                  size={13}
                  class="transition-transform duration-150 {sub.expanded === false ? '-rotate-90' : ''}"
                />
              </button>
            {/if}

            <button
              type="button"
              onclick={() => void removeSubtask(sub.id)}
              aria-label={i18n.t('common.delete')}
              class="opacity-0 group-hover:opacity-100 text-[var(--text-secondary)] hover:text-[var(--status-error)] p-1 transition-opacity"
            >
              <UI_ICONS.X size={13} />
            </button>
          </div>
        </div>

        {#if kids.length > 0 && sub.expanded !== false}
          {#each kids as child (child.id)}
            {@render subtaskRow(child, depth + 1)}
          {/each}
        {/if}
      {/snippet}

      {#if task.type === 'task'}
        <div class="rounded-[16px] bg-[var(--surface-card)] border border-[var(--border-default)] p-2.5 flex flex-col gap-0.5">
          {#each subtasks as sub (sub.id)}
            {@render subtaskRow(sub, 0)}
          {/each}

          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            ondragover={(e) => {
              if (!draggedSubtaskId) return;
              e.preventDefault();
              dropToRoot = true;
            }}
            ondragleave={() => (dropToRoot = false)}
            ondrop={(e) => void handleDropOnRoot(e)}
            class="rounded-[9px] px-1.5 pt-1 transition-colors {dropToRoot ? 'bg-[var(--accent-tint)]' : ''}"
          >
            {#if addingSubtask}
              <form
                onsubmit={(e) => {
                  e.preventDefault();
                  void addSubtask();
                }}
                class="flex items-center gap-2 py-1"
              >
                <input
                  use:focusOnMount
                  type="text"
                  bind:value={newSubtaskTitle}
                  placeholder={i18n.t('task_editor.subtask_placeholder')}
                  class="flex-1 rounded-[8px] bg-[var(--bg-base)] border border-[var(--border-default)] px-2.5 py-1.5 text-[13px] text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent)]"
                />
                <button
                  type="submit"
                  class="px-3 py-1.5 rounded-[8px] bg-[var(--accent)] text-[var(--on-accent)] text-[12px] font-semibold"
                >
                  {i18n.t('common.save')}
                </button>
              </form>
            {:else}
              <button
                type="button"
                onclick={() => (addingSubtask = true)}
                class="inline-flex items-center gap-2 py-1 text-[13.5px] font-medium text-[var(--accent)] hover:brightness-110 self-start"
              >
                <UI_ICONS.Plus size={16} />
                <span>{i18n.t('task_editor.add_subtask')}</span>
              </button>
            {/if}
          </div>
        </div>
      {/if}

      <!-- 9. Subobjects ("Подобъекты") Section -->
      <div class="pt-1">
        <ObjectRelationsSection
          title={i18n.t('relations.children')}
          items={relations.children}
          currentProjectId={currentProjectKey}
          prioritizeCurrentProject={true}
          mentionCounts={childMentionCounts}
          onOpenObject={openRelatedObject}
          onUnlink={(c) => void unlinkChild(c)}
        />
      </div>
    </div>

    <!-- Bottom-Right (+) FAB creating or linking parent/child objects -->
    <FabMenu
      anchorObjectId={task.id}
      existingLinkedIds={existingLinkedIds}
      onLinked={() => void loadTask(task!.id)}
    />
  {/if}
</div>

{#if showDurationModal && task}
  <DurationEnergyModal
    initialMode={pomoMeta.mode}
    initialDurationMin={effectiveDurationMin ?? 25}
    initialPomoCount={pomoMeta.pomoCount}
    initialPomoLenMin={pomoMeta.pomoLenMin}
    initialShortBreakMin={pomoMeta.shortBreakMin}
    initialShortBreakEvery={pomoMeta.shortBreakEvery}
    initialLongBreakMin={pomoMeta.longBreakMin}
    initialLongBreakEvery={pomoMeta.longBreakEvery}
    initialEnergyKind={energyKind}
    onChange={(res) => void saveDurationEnergy(res, false)}
    onApply={(res) => void saveDurationEnergy(res, true)}
    onClose={() => (showDurationModal = false)}
  />
{/if}

{#if showTagSheet && task}
  <TagPickerBottomSheet
    initialSelectedIds={task.tags.map((t) => t.id)}
    onChange={(ids) => void saveTags(ids, false)}
    onApply={(ids) => void saveTags(ids, true)}
    onClose={() => (showTagSheet = false)}
  />
{/if}

{#if showDateSheet && task}
  <DateDurationBottomSheet
    initialDeadlineTs={effectiveDeadlineTs}
    initialScheduledStartTs={effectiveStartTs}
    initialScheduledEndTs={effectiveEndTs}
    initialRangeEndTs={typeof task.metadata?.rangeEndTs === 'number' ? task.metadata.rangeEndTs : null}
    initialIsAllDay={effectiveAllDay}
    initialHasFixedTime={effectiveFixedTime}
    initialReminders={task.reminders}
    initialRepeatRule={typeof task.metadata?.repeatRule === 'string' ? task.metadata.repeatRule : 'none'}
    initialTimezone={typeof task.metadata?.timezone === 'string' ? task.metadata.timezone : 'Europe/Kyiv'}
    initialTimeMode={task.metadata?.timeMode === 'floating' ? 'floating' : 'fixed'}
    onChange={(res) => void saveDateDuration(res, false)}
    onApply={(res) => void saveDateDuration(res, true)}
    onClose={() => (showDateSheet = false)}
  />
{/if}

{#if showImageViewer && imageSrc && task}
  <ImageViewerModal
    src={imageSrc}
    title={fileExt && !titleInput.endsWith(`.${fileExt}`) ? `${titleInput}.${fileExt}` : titleInput || task.title}
    onClose={() => (showImageViewer = false)}
    onDelete={() => void trashCurrentTask()}
  />
{/if}

{#if showTxAmountModal && task}
  <TransactionAmountModal
    initialSignedAmount={txSignedAmount}
    currency={txCurrency}
    onApply={(signed) => {
      const accId = txAccountNode?.id;
      if (accId) void updateTransaction(accId, signed);
    }}
    onClose={() => (showTxAmountModal = false)}
  />
{/if}
