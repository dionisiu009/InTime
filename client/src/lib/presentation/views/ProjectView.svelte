<script lang="ts">
  import { appStore } from '$lib/application/appStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';
  import ObjectCard from '$lib/presentation/cards/ObjectCard.svelte';

  const project = $derived(workspaceStore.activeProject);
  const subprojects = $derived(
    project ? workspaceStore.projects.filter((p) => p.parentProjectId === project.id) : [],
  );
  const viewMode = $derived(project?.cardViewMode ?? appStore.settings.defaultCardViewMode);
  const showDetails = $derived(project?.showDetails ?? true);
</script>

<div class="max-w-3xl mx-auto py-2 flex flex-col gap-3">
  {#if subprojects.length > 0}
    <div class="flex flex-wrap gap-2">
      {#each subprojects as sub (sub.id)}
        <button
          type="button"
          onclick={() => workspaceStore.navigateTo({ kind: 'project', projectId: sub.id })}
          class="inline-flex items-center gap-2 rounded-[12px] bg-[var(--surface-card)] border border-[var(--border-default)] px-3 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:border-[var(--accent)]"
        >
          <AppIcon name={sub.icon ?? 'folder'} size={14} color={sub.color ?? '#A78BFA'} />
          <span>{sub.title}</span>
          <span class="font-mono-num text-[var(--text-secondary)]">{sub.itemCount}</span>
        </button>
      {/each}
    </div>
  {/if}

  {#if workspaceStore.objects.length === 0}
    <div class="rounded-[14px] bg-[var(--surface-card)] border border-[var(--border-default)] p-8 text-center text-sm text-[var(--text-secondary)]">
      {i18n.t('common.empty')}
    </div>
  {:else}
    <div class="flex flex-col gap-[6px]">
      {#each workspaceStore.objects as obj (obj.id)}
        <ObjectCard object={obj} {viewMode} {showDetails} />
      {/each}
    </div>
  {/if}
</div>
