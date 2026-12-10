<script lang="ts">
  import type { Snippet } from 'svelte';
  import { appStore } from '$lib/application/appStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import TopBar from './TopBar.svelte';
  import LeftSpaceDrawer from './LeftSpaceDrawer.svelte';
  import RightInboxBufferDrawer from './RightInboxBufferDrawer.svelte';
  import PinnedBar from './PinnedBar.svelte';
  import FabMenu from './FabMenu.svelte';

  interface Props {
    children: Snippet;
  }

  let { children }: Props = $props();
  const isGraphView = $derived(
    workspaceStore.activeTab?.target.kind === 'tool' &&
      workspaceStore.activeTab.target.toolId === 'graph',
  );
</script>

<div class="h-screen w-screen bg-[var(--bg-base)] text-[var(--text-primary)] flex overflow-hidden relative">
  <!-- Desktop: LeftSpaceDrawer shifts Pinned Rail right cleanly -->
  {#if appStore.isDesktop}
    {#if appStore.showSpaceDrawer}
      <LeftSpaceDrawer />
    {/if}
    <PinnedBar />
  {:else if appStore.showSpaceDrawer}
    <!-- Mobile: Full-width Space drawer above the single bottom PinnedBar -->
    <div class="fixed inset-x-0 top-0 bottom-14 z-40 bg-[var(--bg-base)] flex flex-col">
      <LeftSpaceDrawer />
    </div>
  {/if}

  <!-- Central Workspace -->
  <div class="flex-1 min-w-0 h-full flex flex-col bg-[var(--bg-base)] relative overflow-hidden">
    <TopBar />

    <main
      class={isGraphView
        ? 'flex-1 min-h-0 overflow-hidden p-0 relative'
        : 'flex-1 min-h-0 overflow-y-auto px-3 sm:px-5 pb-24 pt-1'}
    >
      {@render children()}
    </main>

    {#if appStore.isDesktop || !appStore.showSpaceDrawer}
      <FabMenu />
    {/if}

    {#if !appStore.isDesktop}
      <PinnedBar />
    {/if}
  </div>

  <!-- Right Inbox / Buffer Drawer -->
  {#if appStore.isDesktop}
    <RightInboxBufferDrawer />
  {:else if appStore.showRightDrawer}
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="fixed inset-0 z-40 bg-black/65"
      onclick={() => (appStore.showRightDrawer = false)}
    ></div>
    <div class="fixed right-0 top-0 bottom-0 z-50 pl-10 flex">
      <RightInboxBufferDrawer />
    </div>
  {:else if !appStore.showSpaceDrawer}
    <RightInboxBufferDrawer />
  {/if}

  <!-- Toast Banner -->
  {#if appStore.toastText}
    <div
      role="status"
      class="fixed top-14 left-1/2 -translate-x-1/2 z-50 rounded-full bg-[var(--surface-popover)] border border-[var(--accent)] px-4 py-1.5 text-xs font-medium text-[var(--text-primary)]"
    >
      {appStore.toastText}
    </div>
  {/if}
</div>
