<script lang="ts">
  import { appStore } from '$lib/application/appStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { ACCENT_SWATCHES } from '$lib/infrastructure/icons';
  import { ipc } from '$lib/infrastructure/ipc';

  interface Props {
    parentProjectId?: string | null;
    fromSelection?: boolean;
  }

  let { parentProjectId = null, fromSelection = false }: Props = $props();

  let title = $state('');
  let color = $state('#FF7A00');

  async function submit() {
    if (!title.trim()) return;
    try {
      const created = fromSelection
        ? await ipc.createProjectFromSelection(
            parentProjectId,
            title.trim(),
            [...workspaceStore.selectedIds],
            workspaceStore.activeProject?.id ?? null,
          )
        : await ipc.createProject({
            parentProjectId,
            title: title.trim(),
            icon: 'folder',
            color,
          });
      if (fromSelection) workspaceStore.clearSelection();
      appStore.activeModal = null;
      await workspaceStore.refreshMeta();
      await workspaceStore.navigateTo({ kind: 'project', projectId: created.id });
    } catch (err) {
      appStore.showError(err);
    }
  }
</script>

<div class="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4">
  <div class="w-full max-w-sm rounded-[16px] bg-[var(--surface-popover)] border border-[var(--border-default)] p-5 flex flex-col gap-4">
    <h3 class="font-headline text-lg font-semibold">
      {fromSelection ? i18n.t('nav.new_subproject') : i18n.t('nav.new_project')}
    </h3>

    <input
      type="text"
      bind:value={title}
      placeholder={i18n.t('budget.node_name')}
      onkeydown={(e) => e.key === 'Enter' && submit()}
      class="w-full rounded-[12px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3.5 py-2.5 text-sm text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent)]"
    />

    <div class="flex items-center gap-2">
      {#each ACCENT_SWATCHES as sw}
        <button
          type="button"
          onclick={() => (color = sw)}
          aria-label={sw}
          class="h-6 w-6 rounded-full {color === sw ? 'ring-2 ring-white scale-110' : ''}"
          style="background-color: {sw};"
        ></button>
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
        onclick={submit}
        class="rounded-[10px] bg-[var(--accent)] text-[var(--on-accent)] px-5 py-2 text-xs font-semibold"
      >
        {i18n.t('common.create')}
      </button>
    </div>
  </div>
</div>
