<script lang="ts">
  import type { ProjectLinkEntry } from '$lib/domain/types';
  import { appStore } from '$lib/application/appStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { ipc } from '$lib/infrastructure/ipc';

  interface Props {
    action: 'archive' | 'trash';
    objectIds: string[];
    defaultProjectId: string | null;
  }

  let { action, objectIds, defaultProjectId }: Props = $props();

  let links = $state<ProjectLinkEntry[]>([]);
  let selectedProjectIds = $state<Set<string>>(new Set());

  $effect(() => {
    void (async () => {
      if (objectIds.length === 1) {
        const res = await ipc.listObjectProjects(objectIds[0]);
        links = res.filter((l) => l.linkStatus === 'active');
        if (defaultProjectId) {
          selectedProjectIds = new Set([defaultProjectId]);
        } else if (links.length > 0) {
          selectedProjectIds = new Set([links[0].projectId]);
        }
      } else if (defaultProjectId) {
        selectedProjectIds = new Set([defaultProjectId]);
      }
    })();
  });

  function toggle(pid: string) {
    const next = new Set(selectedProjectIds);
    if (next.has(pid)) next.delete(pid);
    else next.add(pid);
    selectedProjectIds = next;
  }

  async function confirm() {
    const pids = [...selectedProjectIds];
    if (pids.length === 0) return;
    try {
      for (const oid of objectIds) {
        if (action === 'archive') {
          await ipc.archiveObjectLinks(oid, pids);
        } else {
          await ipc.trashObjectLinks(oid, pids);
        }
      }
      workspaceStore.clearSelection();
      appStore.activeModal = null;
      await Promise.all([workspaceStore.refreshMeta(), workspaceStore.refreshActiveFeed()]);
    } catch (err) {
      appStore.showError(err);
    }
  }
</script>

<div class="fixed inset-0 z-[65] bg-black/75 flex items-center justify-center p-4">
  <div class="w-full max-w-md rounded-[16px] bg-[var(--surface-popover)] border border-[var(--border-default)] p-5 flex flex-col gap-4">
    <h3 class="font-headline text-lg font-semibold">
      {action === 'archive' ? i18n.t('object.archive_action') : i18n.t('object.trash_action')}
    </h3>
    <p class="text-xs text-[var(--text-secondary)]">
      {i18n.t('object.select_projects_action')}
    </p>

    <div class="flex flex-col gap-2 max-h-52 overflow-y-auto">
      {#each (links.length > 0 ? links : workspaceStore.projects.map((p) => ({ projectId: p.id, projectTitle: p.title }))) as item (item.projectId)}
        <label class="flex items-center gap-2.5 rounded-[10px] bg-[var(--surface-card)] border border-[var(--border-default)] px-3 py-2 text-sm cursor-pointer">
          <input
            type="checkbox"
            checked={selectedProjectIds.has(item.projectId)}
            onchange={() => toggle(item.projectId)}
            class="accent-[#FF7A00]"
          />
          <span class="truncate">{item.projectTitle}</span>
        </label>
      {/each}
    </div>

    <div class="flex items-center justify-end gap-2">
      <button
        type="button"
        onclick={() => (appStore.activeModal = null)}
        class="rounded-[10px] bg-[var(--surface-card)] border border-[var(--border-default)] px-4 py-2 text-xs"
      >
        {i18n.t('common.cancel')}
      </button>
      <button
        type="button"
        onclick={confirm}
        class="rounded-[10px] px-4 py-2 text-xs font-semibold text-black {action === 'trash'
          ? 'bg-[var(--status-error)]'
          : 'bg-[var(--accent)]'}"
      >
        {i18n.t('common.done')}
      </button>
    </div>
  </div>
</div>
