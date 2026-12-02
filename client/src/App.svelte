<script lang="ts">
  import { onMount } from 'svelte';
  import { workspace } from '$lib/application/stores.svelte';
  import Sidebar from '$lib/presentation/Sidebar.svelte';
  import TaskGrid from '$lib/presentation/TaskGrid.svelte';
  import TimeBlockingCalendar from '$lib/presentation/TimeBlockingCalendar.svelte';
  import KnowledgeGraph from '$lib/presentation/KnowledgeGraph.svelte';
  import PomodoroFocusView from '$lib/presentation/PomodoroFocusView.svelte';

  onMount(() => {
    void workspace.bootstrap();
  });
</script>

<div class="flex min-h-screen bg-slate-950 text-slate-100">
  {#if !workspace.focusMode}
    <Sidebar />
  {/if}

  <main class="flex-1 p-6 space-y-6 overflow-y-auto">
    <PomodoroFocusView />

    {#if !workspace.focusMode}
      <div class="grid grid-cols-1 gap-6 lg:grid-cols-2">
        <TaskGrid />
        <TimeBlockingCalendar />
      </div>

      {#if workspace.activeView === 'notes'}
        <KnowledgeGraph />
      {/if}
    {/if}
  </main>
</div>
