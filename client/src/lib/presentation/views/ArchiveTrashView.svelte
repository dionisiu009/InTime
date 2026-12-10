<script lang="ts">
  import type { ProjectLinkEntry, TrashedOrArchivedEntry } from '$lib/domain/types';
  import { appStore } from '$lib/application/appStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { ipc } from '$lib/infrastructure/ipc';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import ObjectCard from '$lib/presentation/cards/ObjectCard.svelte';

  interface Props {
    mode: 'archive' | 'trash';
  }

  let { mode }: Props = $props();

  const entries = $derived(
    mode === 'archive' ? workspaceStore.archivedEntries : workspaceStore.trashedEntries,
  );

  // Guarded "Delete from device" state (Section 6.2)
  let deleteDeviceTarget = $state<TrashedOrArchivedEntry | null>(null);
  let remainingLinks = $state<ProjectLinkEntry[]>([]);
  let checkedProjectIds = $state<Set<string>>(new Set());

  const allChecked = $derived(
    remainingLinks.length === 0 ||
      remainingLinks.every((l) => checkedProjectIds.has(l.projectId)),
  );

  async function restore(entry: TrashedOrArchivedEntry) {
    try {
      await ipc.restoreObjectLink(entry.object.id, entry.projectId);
      await Promise.all([workspaceStore.refreshMeta(), workspaceStore.refreshActiveFeed()]);
    } catch (err) {
      appStore.showError(err);
    }
  }

  async function removeLink(entry: TrashedOrArchivedEntry) {
    try {
      await ipc.deleteObjectLinkPermanently(entry.object.id, entry.projectId);
      await Promise.all([workspaceStore.refreshMeta(), workspaceStore.refreshActiveFeed()]);
    } catch (err) {
      appStore.showError(err);
    }
  }

  async function openDeleteFromDevice(entry: TrashedOrArchivedEntry) {
    deleteDeviceTarget = entry;
    checkedProjectIds = new Set();
    try {
      const links = await ipc.listObjectProjects(entry.object.id);
      remainingLinks = links.filter((l) => l.linkStatus === 'active');
    } catch (err) {
      appStore.showError(err);
    }
  }

  function toggleProjectConfirm(projectId: string) {
    const next = new Set(checkedProjectIds);
    if (next.has(projectId)) next.delete(projectId);
    else next.add(projectId);
    checkedProjectIds = next;
  }

  async function confirmDeleteFromDevice() {
    if (!deleteDeviceTarget || !allChecked) return;
    try {
      await ipc.deleteObjectFromDevice(deleteDeviceTarget.object.id);
      deleteDeviceTarget = null;
      await Promise.all([workspaceStore.refreshMeta(), workspaceStore.refreshActiveFeed()]);
    } catch (err) {
      appStore.showError(err);
    }
  }
</script>

<div class="max-w-3xl mx-auto py-2 flex flex-col gap-3">
  {#if entries.length === 0}
    <div class="rounded-[14px] bg-[var(--surface-card)] border border-[var(--border-default)] p-8 text-center text-sm text-[var(--text-secondary)]">
      {i18n.t('common.empty')}
    </div>
  {:else}
    {#each entries as entry (`${entry.projectId}:${entry.object.id}`)}
      <div class="rounded-[14px] bg-[var(--bg-base)] border border-[var(--border-default)] p-2 flex flex-col gap-2">
        <div class="flex items-center justify-between gap-2 px-1">
          <span class="text-xs font-medium text-[var(--text-secondary)] truncate">
            {i18n.t('common.projects')}: <strong class="text-[var(--text-primary)]">{entry.projectTitle}</strong>
          </span>
          <div class="flex items-center gap-1.5 shrink-0">
            <button
              type="button"
              onclick={() => restore(entry)}
              class="inline-flex items-center gap-1 rounded-[8px] bg-[var(--surface-card)] border border-[var(--border-default)] px-2.5 py-1 text-xs text-[var(--text-primary)] hover:border-[var(--accent)]"
            >
              <UI_ICONS.RotateCcw size={12} />
              <span>{i18n.t('common.restore')}</span>
            </button>
            <button
              type="button"
              onclick={() => removeLink(entry)}
              class="inline-flex items-center gap-1 rounded-[8px] bg-[var(--surface-card)] border border-[var(--border-default)] px-2.5 py-1 text-xs text-[var(--status-error)] hover:border-[var(--status-error)]"
            >
              <UI_ICONS.Trash2 size={12} />
              <span>{i18n.t('object.delete_permanently')}</span>
            </button>
            {#if mode === 'trash'}
              <button
                type="button"
                onclick={() => openDeleteFromDevice(entry)}
                class="rounded-[8px] bg-[var(--status-error-tint)] text-[var(--status-error-text)] px-2.5 py-1 text-xs font-medium"
              >
                {i18n.t('object.delete_from_device')}
              </button>
            {/if}
          </div>
        </div>
        <ObjectCard object={entry.object} viewMode="compact" />
      </div>
    {/each}
  {/if}
</div>

{#if deleteDeviceTarget}
  <div class="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4">
    <div class="w-full max-w-md rounded-[16px] bg-[var(--surface-popover)] border border-[var(--status-error)] p-5 flex flex-col gap-4">
      <h3 class="font-headline text-lg font-semibold text-[var(--status-error)]">
        {i18n.t('object.delete_from_device')}
      </h3>
      <p class="text-xs text-[var(--text-secondary)]">
        {i18n.t('object.delete_device_warning')}
      </p>

      {#if remainingLinks.length > 0}
        <div class="flex flex-col gap-2 max-h-44 overflow-y-auto">
          {#each remainingLinks as link (link.projectId)}
            <label class="flex items-center gap-2.5 rounded-[10px] bg-[var(--surface-card)] border border-[var(--border-default)] px-3 py-2 cursor-pointer text-sm">
              <input
                type="checkbox"
                checked={checkedProjectIds.has(link.projectId)}
                onchange={() => toggleProjectConfirm(link.projectId)}
                class="accent-[#EF4444]"
              />
              <span class="truncate">{link.projectTitle}</span>
            </label>
          {/each}
        </div>
      {/if}

      <div class="flex items-center justify-end gap-2">
        <button
          type="button"
          onclick={() => (deleteDeviceTarget = null)}
          class="rounded-[10px] bg-[var(--surface-card)] border border-[var(--border-default)] px-4 py-2 text-xs font-medium"
        >
          {i18n.t('common.cancel')}
        </button>
        <button
          type="button"
          disabled={!allChecked}
          onclick={confirmDeleteFromDevice}
          class="rounded-[10px] bg-[var(--status-error)] text-black px-4 py-2 text-xs font-semibold disabled:opacity-35"
        >
          {i18n.t('object.delete_from_device')}
        </button>
      </div>
    </div>
  </div>
{/if}
