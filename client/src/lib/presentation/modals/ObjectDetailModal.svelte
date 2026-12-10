<script lang="ts">
  import type { CommentDto, ObjectCardDto, ProjectLinkEntry, TaskStatus } from '$lib/domain/types';
  import { appStore } from '$lib/application/appStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { ipc } from '$lib/infrastructure/ipc';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';
  import ProjectPickerDropdown from '$lib/presentation/common/ProjectPickerDropdown.svelte';

  interface Props {
    objectId: string;
  }

  let { objectId }: Props = $props();

  let object = $state<ObjectCardDto | null>(null);
  let projectLinks = $state<ProjectLinkEntry[]>([]);
  let comments = $state<CommentDto[]>([]);
  let editTitle = $state('');
  let editDesc = $state('');
  let newComment = $state('');

  const activeProjectId = $derived(
    object && object.projectId && object.projectId !== 'inbox'
      ? object.projectId
      : (projectLinks.find((l) => l.linkStatus === 'active')?.projectId ?? null),
  );

  const isCompleted = $derived(
    object?.type === 'task' && object.task
      ? object.task.status === 'done'
      : Boolean(object?.metadata?.completed),
  );

  async function toggleCompleted() {
    if (!object) return;
    if (object.type === 'task' && object.task) {
      const next = object.task.status === 'done' ? 'todo' : 'done';
      await workspaceStore.setTaskStatus(object.id, next);
      await loadDetail();
      return;
    }
    await workspaceStore.updateObject({
      id: object.id,
      metadata: { ...(object.metadata ?? {}), completed: !Boolean(object.metadata?.completed) },
    });
    await loadDetail();
  }

  async function loadDetail() {
    try {
      const [det, links, cmts] = await Promise.all([
        ipc.getObjectDetail(objectId),
        ipc.listObjectProjects(objectId),
        ipc.listComments(objectId),
      ]);
      object = det;
      editTitle = det.title;
      editDesc = det.description;
      projectLinks = links;
      comments = cmts;
    } catch (err) {
      appStore.showError(err);
    }
  }

  $effect(() => {
    void loadDetail();
  });

  async function saveChanges() {
    if (!object) return;
    await workspaceStore.updateObject({
      id: object.id,
      title: editTitle,
      description: editDesc,
    });
    await loadDetail();
    appStore.showToast(i18n.t('common.done'));
  }

  async function setStatus(status: TaskStatus) {
    if (!object) return;
    await workspaceStore.setTaskStatus(object.id, status);
    await loadDetail();
  }

  async function submitComment() {
    if (!object || !newComment.trim()) return;
    try {
      await ipc.addComment(object.id, newComment.trim());
      newComment = '';
      await Promise.all([loadDetail(), workspaceStore.refreshActiveFeed()]);
    } catch (err) {
      appStore.showError(err);
    }
  }

  async function changeProject(projectId: string | null) {
    if (!object) return;
    await ipc.setObjectProject(object.id, projectId);
    await Promise.all([loadDetail(), workspaceStore.refreshMeta(), workspaceStore.refreshActiveFeed()]);
  }
</script>

<div class="fixed inset-0 z-[65] bg-black/75 flex items-center justify-center p-4">
  <div class="w-full max-w-xl rounded-[16px] bg-[var(--surface-popover)] border border-[var(--border-default)] p-5 flex flex-col gap-4 max-h-[90vh] overflow-y-auto">
    {#if object}
      <div class="flex items-center justify-between gap-2">
        <div class="flex items-center gap-2 min-w-0">
          <AppIcon name={object.customIcon} fallbackType={object.type} size={18} color={object.accentColor} />
          <span class="text-xs font-medium uppercase tracking-wider text-[var(--text-secondary)]">
            {i18n.t(`type.${object.type}`)}
          </span>
        </div>
        <div class="flex items-center gap-1.5 shrink-0">
          <button
            type="button"
            onclick={() =>
              object &&
              (appStore.activeModal = {
                kind: 'icon_picker',
                target: 'object',
                targetId: object.id,
                currentIcon: object.customIcon,
                currentColor: object.accentColor,
              })}
            class="rounded-[8px] bg-[var(--surface-card)] border border-[var(--border-default)] px-2.5 py-1 text-xs hover:border-[var(--accent)]"
          >
            {i18n.t('nav.personalize')}
          </button>
          <button
            type="button"
            onclick={() =>
              object &&
              (appStore.activeModal = {
                kind: 'multi_project',
                action: 'trash',
                objectIds: [object.id],
                defaultProjectId: workspaceStore.activeProject?.id ?? null,
              })}
            class="rounded-[8px] bg-[var(--status-error-tint)] text-[var(--status-error-text)] px-2.5 py-1 text-xs"
          >
            {i18n.t('object.trash_action')}
          </button>
          <button
            type="button"
            onclick={() => (appStore.activeModal = null)}
            class="px-2 py-1 text-sm text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
          >
            ✕
          </button>
        </div>
      </div>

      {#if object.parentObjectId && object.parentObjectTitle}
        <button
          type="button"
          onclick={() => {
            const pid = object?.parentObjectId;
            if (!pid) return;
            const parentObj = workspaceStore.allObjects.find((o) => o.id === pid);
            appStore.activeModal = null;
            if (parentObj?.type === 'task') {
              workspaceStore.openTaskEditor(pid);
            } else {
              appStore.activeModal = { kind: 'object_detail', objectId: pid };
            }
          }}
          class="inline-flex items-center gap-1 text-xs text-[var(--text-secondary)] hover:text-[var(--accent)] self-start"
        >
          <span>{object.parentObjectTitle}</span>
          <span>›</span>
        </button>
      {/if}

      <div class="flex items-center gap-2.5">
        <button
          type="button"
          onclick={() => void toggleCompleted()}
          aria-label="Toggle completed"
          class="h-5 w-5 rounded-[6px] border-[1.8px] flex items-center justify-center shrink-0 transition-colors"
          style="border-color: {object.accentColor ?? 'var(--accent)'}; background-color: {isCompleted
            ? object.accentColor ?? 'var(--accent)'
            : 'transparent'};"
        >
          {#if isCompleted}
            <UI_ICONS.Check size={13} class="text-black" strokeWidth={3} />
          {/if}
        </button>
        {#if object.customIcon}
          <AppIcon name={object.customIcon} size={20} color={object.accentColor} class="shrink-0" />
        {/if}
        <input
          type="text"
          bind:value={editTitle}
          class="flex-1 min-w-0 rounded-[12px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3.5 py-2 text-base font-medium text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent)]"
        />
      </div>

      <textarea
        rows="3"
        bind:value={editDesc}
        class="w-full rounded-[12px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3.5 py-2 text-sm text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent)]"
      ></textarea>

      {#if object.task}
        <div class="flex flex-wrap gap-1.5">
          {#each (['todo', 'in_progress', 'done', 'wont_do'] as const) as st}
            <button
              type="button"
              onclick={() => setStatus(st)}
              class="rounded-full px-3 py-1 text-xs font-medium border {object.task.status === st
                ? 'border-[var(--accent)] bg-[var(--accent-tint)] text-[var(--accent)]'
                : 'border-[var(--border-default)] bg-[var(--surface-card)] text-[var(--text-secondary)]'}"
            >
              {i18n.t(`task.status.${st}`)}
            </button>
          {/each}
        </div>
      {/if}

      <!-- Strict Single-Project / Inbox Selector -->
      <div class="rounded-[12px] bg-[var(--surface-card)] border border-[var(--border-default)] p-3 flex flex-col gap-2">
        <div class="text-xs font-medium text-[var(--text-secondary)]">{i18n.t('common.projects')}</div>
        <ProjectPickerDropdown
          projects={workspaceStore.projects}
          selectedProjectId={activeProjectId}
          onSelect={(pid) => void changeProject(pid)}
          triggerVariant="field"
        />
      </div>

      <!-- Comments -->
      <div class="rounded-[12px] bg-[var(--surface-card)] border border-[var(--border-default)] p-3 flex flex-col gap-2">
        <div class="flex items-center gap-1.5 text-xs font-medium text-[var(--text-secondary)]">
          <UI_ICONS.MessageSquare size={13} />
          <span>{i18n.t('common.comments')} ({comments.length})</span>
        </div>
        {#each comments as c (c.id)}
          <div class="rounded-[8px] bg-[var(--bg-base)] px-3 py-2 text-xs">
            <div class="flex items-center justify-between text-[var(--text-secondary)] mb-0.5">
              <span class="font-medium text-[var(--accent)]">@{c.authorId}</span>
              <span class="font-mono-num">{i18n.formatDate(c.createdAt, true)}</span>
            </div>
            <p class="text-[var(--text-primary)]">{c.body}</p>
          </div>
        {/each}
        <div class="flex gap-2">
          <input
            type="text"
            bind:value={newComment}
            placeholder={i18n.t('common.add_comment')}
            onkeydown={(e) => e.key === 'Enter' && submitComment()}
            class="flex-1 rounded-[8px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3 py-1.5 text-xs"
          />
          <button
            type="button"
            onclick={submitComment}
            class="rounded-[8px] bg-[var(--accent)] text-[var(--on-accent)] px-3 py-1.5 text-xs font-semibold"
          >
            {i18n.t('common.send')}
          </button>
        </div>
      </div>

      <div class="flex items-center justify-end gap-2 pt-2 border-t border-[var(--border-default)]">
        <button
          type="button"
          onclick={() => (appStore.activeModal = null)}
          class="rounded-[10px] bg-[var(--surface-card)] border border-[var(--border-default)] px-4 py-2 text-xs"
        >
          {i18n.t('common.close')}
        </button>
        <button
          type="button"
          onclick={saveChanges}
          class="rounded-[10px] bg-[var(--accent)] text-[var(--on-accent)] px-5 py-2 text-xs font-semibold"
        >
          {i18n.t('common.save')}
        </button>
      </div>
    {/if}
  </div>
</div>
