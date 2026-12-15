<script lang="ts">
  import { onMount } from 'svelte';
  import { appStore } from '$lib/application/appStore.svelte';
  import { budgetStore } from '$lib/application/budgetStore.svelte';
  import { schedulerStore } from '$lib/application/schedulerStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import AppShell from '$lib/presentation/shell/AppShell.svelte';
  import ProjectView from '$lib/presentation/views/ProjectView.svelte';
  import ObjectTypeView from '$lib/presentation/views/ObjectTypeView.svelte';
  import ArchiveTrashView from '$lib/presentation/views/ArchiveTrashView.svelte';
  import TasksTodayView from '$lib/presentation/views/TasksTodayView.svelte';
  import FocusPomodoroView from '$lib/presentation/views/FocusPomodoroView.svelte';
  import BudgetView from '$lib/presentation/views/BudgetView.svelte';
  import GraphView from '$lib/presentation/views/GraphView.svelte';
  import SearchView from '$lib/presentation/views/SearchView.svelte';
  import TestsBenchmarkView from '$lib/presentation/views/TestsBenchmarkView.svelte';
  import TaskEditorView from '$lib/presentation/views/TaskEditorView.svelte';
  import CreateObjectModal from '$lib/presentation/modals/CreateObjectModal.svelte';
  import ObjectDetailModal from '$lib/presentation/modals/ObjectDetailModal.svelte';
  import IconPickerModal from '$lib/presentation/modals/IconPickerModal.svelte';
  import SettingsModal from '$lib/presentation/modals/SettingsModal.svelte';
  import BiorhythmsModal from '$lib/presentation/modals/BiorhythmsModal.svelte';
  import ProjectScheduleModal from '$lib/presentation/modals/ProjectScheduleModal.svelte';
  import MultiProjectActionModal from '$lib/presentation/modals/MultiProjectActionModal.svelte';
  import CreateProjectModal from '$lib/presentation/modals/CreateProjectModal.svelte';
  import BudgetTxModal from '$lib/presentation/modals/BudgetTxModal.svelte';
  import BudgetNodeModal from '$lib/presentation/modals/BudgetNodeModal.svelte';
  import BudgetDateRangeModal from '$lib/presentation/modals/BudgetDateRangeModal.svelte';
  import BudgetProjectPickerModal from '$lib/presentation/modals/BudgetProjectPickerModal.svelte';

  onMount(() => {
    const stopResponsive = appStore.initResponsiveListener();
    void (async () => {
      await appStore.loadSettings();
      await Promise.all([
        workspaceStore.bootstrap(),
        budgetStore.load(),
        schedulerStore.load(),
      ]);
    })();
    return stopResponsive;
  });
</script>

{#if i18n.ready}
  <AppShell>
    {@const target = workspaceStore.activeTab?.target}
    {#if target?.kind === 'project'}
      <ProjectView />
    {:else if target?.kind === 'tool' && target.toolId === 'tasks'}
      <TasksTodayView />
    {:else if target?.kind === 'tool' && target.toolId === 'focus'}
      <FocusPomodoroView />
    {:else if target?.kind === 'tool' && target.toolId === 'budget'}
      <BudgetView />
    {:else if target?.kind === 'tool' && target.toolId === 'graph'}
      <GraphView />
    {:else if target?.kind === 'tool' && target.toolId === 'tests'}
      <TestsBenchmarkView />
    {:else if target?.kind === 'tool' && target.toolId === 'search'}
      <SearchView />
    {:else if target?.kind === 'tool' && target.toolId === 'archive'}
      <ArchiveTrashView mode="archive" />
    {:else if target?.kind === 'tool' && target.toolId === 'trash'}
      <ArchiveTrashView mode="trash" />
    {:else}
      <ObjectTypeView />
    {/if}
  </AppShell>

  {#if workspaceStore.activeTaskEditorId}
    <TaskEditorView objectId={workspaceStore.activeTaskEditorId} />
  {/if}

  {#if appStore.activeModal?.kind === 'create_object'}
    <CreateObjectModal
      defaultType={appStore.activeModal.defaultType}
      projectId={appStore.activeModal.projectId}
      parentObjectId={appStore.activeModal.parentObjectId}
      onCreated={appStore.activeModal.onCreated}
    />
  {:else if appStore.activeModal?.kind === 'object_detail'}
    <ObjectDetailModal objectId={appStore.activeModal.objectId} />
  {:else if appStore.activeModal?.kind === 'icon_picker'}
    <IconPickerModal
      target={appStore.activeModal.target}
      targetId={appStore.activeModal.targetId}
      currentIcon={appStore.activeModal.currentIcon}
      currentColor={appStore.activeModal.currentColor}
      currentTitle={appStore.activeModal.currentTitle}
    />
  {:else if appStore.activeModal?.kind === 'settings'}
    <SettingsModal />
  {:else if appStore.activeModal?.kind === 'biorhythms'}
    <BiorhythmsModal onClose={() => (appStore.activeModal = null)} />
  {:else if appStore.activeModal?.kind === 'project_schedule'}
    <ProjectScheduleModal
      projectId={appStore.activeModal.projectId}
      onClose={() => (appStore.activeModal = null)}
    />
  {:else if appStore.activeModal?.kind === 'multi_project'}
    <MultiProjectActionModal
      action={appStore.activeModal.action}
      objectIds={appStore.activeModal.objectIds}
      defaultProjectId={appStore.activeModal.defaultProjectId}
    />
  {:else if appStore.activeModal?.kind === 'create_project'}
    <CreateProjectModal
      parentProjectId={appStore.activeModal.parentProjectId}
      fromSelection={appStore.activeModal.fromSelection}
    />
  {/if}

  {#if budgetStore.txModalOpen}
    <BudgetTxModal />
  {/if}
  {#if budgetStore.nodeModalOpen}
    <BudgetNodeModal />
  {/if}
  {#if budgetStore.dateRangeModalOpen}
    <BudgetDateRangeModal />
  {/if}
  {#if budgetStore.projectPickerOpen}
    <BudgetProjectPickerModal />
  {/if}
{:else}
  <div class="h-screen w-screen bg-black flex items-center justify-center text-[#8E8E93] text-sm">
    InTime...
  </div>
{/if}
