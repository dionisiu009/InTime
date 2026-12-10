<script lang="ts">
  import type { ObjectCardDto } from '$lib/domain/types';
  import { appStore } from '$lib/application/appStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { ipc } from '$lib/infrastructure/ipc';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';

  let searchOpen = $state(false);
  let searchQuery = $state('');
  let sortAsc = $state(false);

  const filteredInbox = $derived(
    workspaceStore.inboxObjects
      .filter((o) => {
        if (!searchQuery.trim()) return true;
        const q = searchQuery.toLowerCase();
        return o.title.toLowerCase().includes(q) || o.description.toLowerCase().includes(q);
      })
      .sort((a, b) => (sortAsc ? a.createdAt - b.createdAt : b.createdAt - a.createdAt)),
  );

  const filteredBuffer = $derived(
    workspaceStore.bufferItems
      .filter((b) => {
        if (!searchQuery.trim()) return true;
        const q = searchQuery.toLowerCase();
        return b.object.title.toLowerCase().includes(q);
      })
      .sort((a, b) => (sortAsc ? a.createdAt - b.createdAt : b.createdAt - a.createdAt)),
  );

  function selectAllVisible() {
    if (appStore.rightPanelMode === 'inbox') {
      workspaceStore.selectAll(filteredInbox.map((o) => o.id));
    } else {
      workspaceStore.selectAll(filteredBuffer.map((b) => b.object.id));
    }
  }

  function handleDragObject(e: DragEvent, objectId: string) {
    e.dataTransfer?.setData('application/x-intime-objects', JSON.stringify([objectId]));
  }

  function handleDragBuffer(e: DragEvent, bufferId: string) {
    e.dataTransfer?.setData('application/x-intime-buffer', bufferId);
  }

  function openObject(obj: ObjectCardDto) {
    workspaceStore.openObjectEditor(obj.id);
  }
</script>

<!-- Ear-Tab Handle when collapsed on right edge (supports drag-over to auto-open Buffer) -->
{#if !appStore.showRightDrawer}
  <button
    type="button"
    onclick={() => (appStore.showRightDrawer = true)}
    ondragover={(e) => {
      e.preventDefault();
      appStore.rightPanelMode = 'buffer';
      appStore.showRightDrawer = true;
    }}
    aria-label={i18n.t('nav.inbox')}
    class="fixed right-0 top-1/2 -translate-y-1/2 z-30 w-7 h-24 flex items-center justify-center text-[var(--text-primary)]"
  >
    <svg viewBox="0 0 28 96" class="absolute inset-0 w-7 h-24 pointer-events-none" aria-hidden="true">
      <path d="M 28,0 C 28,18 2,24 2,48 C 2,72 28,78 28,96 Z" fill="var(--surface-popover)" />
      <path d="M 28,0 C 28,18 2,24 2,48 C 2,72 28,78 28,96" fill="none" stroke="var(--border-default)" stroke-width="1" />
    </svg>
    <UI_ICONS.ChevronLeft size={16} class="relative z-10 ml-1" />
  </button>
{/if}

{#if appStore.showRightDrawer}
  <aside
    aria-label="{i18n.t('nav.inbox')} / {i18n.t('nav.buffer')}"
    ondragover={(e) => e.preventDefault()}
    ondrop={async (e) => {
      e.preventDefault();
      const objIdsJson = e.dataTransfer?.getData('application/x-intime-objects');
      if (objIdsJson) {
        try {
          const ids = JSON.parse(objIdsJson) as string[];
          if (ids.length > 0) {
            appStore.rightPanelMode = 'buffer';
            await workspaceStore.addToBuffer(ids, 'copy');
          }
        } catch {
          // ignore
        }
      }
    }}
    class="relative w-[300px] sm:w-[320px] h-full bg-[var(--surface-popover)] rounded-l-[20px] border-l border-[var(--border-default)] flex flex-col justify-between shrink-0"
  >
    <!-- Vertical-Center Concave Ear-Tab (<) matching Stitch -->
    <button
      type="button"
      onclick={() => (appStore.showRightDrawer = false)}
      aria-label={i18n.t('common.close')}
      class="absolute right-full top-1/2 -translate-y-1/2 -mr-px w-7 h-24 flex items-center justify-center text-[var(--text-primary)]"
    >
      <svg viewBox="0 0 28 96" class="absolute inset-0 w-7 h-24 pointer-events-none" aria-hidden="true">
        <path d="M 28,0 C 28,18 2,24 2,48 C 2,72 28,78 28,96 Z" fill="var(--surface-popover)" />
        <path d="M 28,0 C 28,18 2,24 2,48 C 2,72 28,78 28,96" fill="none" stroke="var(--border-default)" stroke-width="1" />
      </svg>
      <UI_ICONS.ChevronRight size={16} class="relative z-10 ml-1" />
    </button>

    <!-- Top 3-Zone Toolbar -->
    <div class="shrink-0">
      <div class="px-3 pt-4 pb-2.5 flex items-center justify-between gap-2">
        <button
          type="button"
          onclick={() => (searchOpen = !searchOpen)}
          aria-label={i18n.t('common.search')}
          class="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full hover:bg-[var(--surface-card)] {searchOpen
            ? 'text-[var(--accent)]'
            : 'text-[var(--text-primary)]'}"
        >
          <UI_ICONS.Search size={16} />
        </button>

        <!-- Pill Segmented Control: Inbox | Buffer -->
        <div
          role="tablist"
          class="inline-flex items-center rounded-full bg-[var(--bg-base)] border border-[var(--border-default)] p-1 min-w-0"
        >
          <button
            role="tab"
            type="button"
            aria-selected={appStore.rightPanelMode === 'inbox'}
            onclick={() => (appStore.rightPanelMode = 'inbox')}
            class="rounded-full px-3 py-1 text-[12.5px] font-medium truncate transition-colors {appStore.rightPanelMode === 'inbox'
              ? 'bg-[var(--accent-tint)] text-[var(--accent)]'
              : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
          >
            {i18n.t('nav.inbox')}
          </button>
          <button
            role="tab"
            type="button"
            aria-selected={appStore.rightPanelMode === 'buffer'}
            onclick={() => (appStore.rightPanelMode = 'buffer')}
            class="rounded-full px-3 py-1 text-[12.5px] font-medium truncate transition-colors {appStore.rightPanelMode === 'buffer'
              ? 'bg-[var(--accent-tint)] text-[var(--accent)]'
              : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
          >
            {i18n.t('nav.buffer')}
          </button>
        </div>

        <!-- Combined Sort / Filter diagonal slash icon -->
        <button
          type="button"
          onclick={() => (sortAsc = !sortAsc)}
          aria-label="Sort / Filter"
          class="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full text-[var(--text-primary)] hover:bg-[var(--surface-card)]"
        >
          <UI_ICONS.SlidersHorizontal size={16} />
        </button>
      </div>

      {#if searchOpen}
        <div class="px-3 pb-2">
          <input
            type="text"
            bind:value={searchQuery}
            placeholder={i18n.t('common.search')}
            class="w-full rounded-[10px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3 py-1.5 text-sm text-[var(--text-primary)] placeholder:text-[var(--text-secondary)] focus:outline-none focus:border-[var(--accent)]"
          />
        </div>
      {/if}
    </div>

    <!-- Scrollable List -->
    <div class="flex-1 overflow-y-auto px-3 py-2 flex flex-col gap-2">
      {#if appStore.rightPanelMode === 'inbox'}
        {#if filteredInbox.length === 0}
          <p class="text-xs text-[var(--text-secondary)] text-center py-8">{i18n.t('common.empty')}</p>
        {:else}
          {#each filteredInbox as obj (obj.id)}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div
              draggable="true"
              ondragstart={(e) => handleDragObject(e, obj.id)}
              onclick={() => openObject(obj)}
              onkeydown={(e) => e.key === 'Enter' && openObject(obj)}
              role="button"
              tabindex="0"
              class="rounded-[14px] bg-[var(--surface-card)] border p-3 cursor-pointer transition-colors hover:bg-[var(--surface-card-hover)] {obj.fileMissing
                ? 'border-[1.5px] border-[var(--status-error)]'
                : 'border-[var(--border-default)]'}"
            >
              <div class="flex items-center gap-2 min-w-0">
                <AppIcon name={obj.customIcon} fallbackType={obj.type} size={15} color={obj.accentColor} class="shrink-0" />
                <span class="text-sm font-medium text-[var(--text-primary)] truncate">{obj.title}</span>
              </div>
              {#if obj.fileMissing}
                <div class="mt-1 text-[11px] font-medium text-[var(--status-error)]">
                  {i18n.t('object.file_not_found')}
                </div>
              {:else if obj.description}
                <p class="mt-1 text-xs text-[var(--text-secondary)] line-clamp-2">{obj.description}</p>
              {/if}
            </div>
          {/each}
        {/if}
      {:else}
        {#if filteredBuffer.length === 0}
          <p class="text-xs text-[var(--text-secondary)] text-center py-8">{i18n.t('common.empty')}</p>
        {:else}
          {#each filteredBuffer as item (item.id)}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div
              draggable="true"
              ondragstart={(e) => handleDragBuffer(e, item.id)}
              class="rounded-[14px] bg-[var(--surface-card)] border-[1.5px] border-dashed border-[var(--border-cut)] p-3"
            >
              <div class="flex items-center justify-between gap-2 text-[11px] text-[var(--text-secondary)] mb-1.5">
                <span class="flex items-center gap-1 min-w-0 truncate">
                  {#if item.operation === 'cut'}
                    <UI_ICONS.Scissors size={12} class="shrink-0" />
                    <span class="truncate">
                      {i18n.t('object.cut_from', { project: item.sourceProjectTitle ?? i18n.t('nav.inbox') })}
                    </span>
                  {:else}
                    <UI_ICONS.Copy size={12} class="shrink-0" />
                    <span class="truncate">
                      {i18n.t('object.copied_from', { project: item.sourceProjectTitle ?? i18n.t('nav.inbox') })}
                    </span>
                  {/if}
                </span>
                <button
                  type="button"
                  onclick={async () => {
                    workspaceStore.bufferItems = await ipc.removeFromBuffer(item.id);
                  }}
                  class="text-[var(--text-secondary)] hover:text-[var(--text-primary)] shrink-0"
                >
                  ×
                </button>
              </div>
              <div class="text-sm font-medium text-[var(--text-primary)] truncate">
                {item.object.title}
              </div>
              {#if workspaceStore.activeProject}
                <button
                  type="button"
                  onclick={() =>
                    workspaceStore.activeProject &&
                    workspaceStore.pasteFromBuffer(item.id, workspaceStore.activeProject.id)}
                  class="mt-2 w-full rounded-[8px] bg-[var(--accent-tint)] text-[var(--accent)] py-1 text-xs font-medium hover:opacity-90"
                >
                  {i18n.t('object.paste_here')} ({workspaceStore.activeProject.title})
                </button>
              {/if}
            </div>
          {/each}
        {/if}
      {/if}
    </div>

    <!-- Bottom-right "Select all" button matching bottom bar height -->
    <div class="h-14 px-3 border-t border-[var(--border-default)] flex items-center justify-end shrink-0">
      <button
        type="button"
        onclick={selectAllVisible}
        class="h-9 px-3.5 rounded-full bg-[var(--surface-card)] border border-[var(--border-default)] text-xs font-medium text-[var(--text-primary)] hover:border-[var(--accent)] hover:text-[var(--accent)] transition-colors truncate"
      >
        {i18n.t('common.select_all')}
      </button>
    </div>
  </aside>
{/if}
