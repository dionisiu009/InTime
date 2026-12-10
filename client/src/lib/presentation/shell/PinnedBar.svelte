<script lang="ts">
  import type { ObjectType, PinnedEntityType, PinnedItemDto, ToolId } from '$lib/domain/types';
  import { appStore } from '$lib/application/appStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { setCompactDragImage } from '$lib/infrastructure/dragGhost';
  import { getDefaultTypeColor, UI_ICONS } from '$lib/infrastructure/icons';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';

  let pinDropActive = $state(false);
  let dragOverPinnedId = $state<string | null>(null);
  let dragOverBottomSlot = $state<number | null>(null);

  const FALLBACK_BOTTOM_BAR: PinnedItemDto[] = [
    {
      id: 'slot-0',
      entityType: 'object_type',
      entityId: 'task',
      label: 'task',
      icon: 'check-square',
      color: '#FF7A00',
      sortOrder: 0,
    },
    {
      id: 'slot-1',
      entityType: 'tool',
      entityId: 'tasks',
      label: 'tasks',
      icon: 'calendar',
      color: '#FF7A00',
      sortOrder: 1,
    },
    {
      id: 'slot-2',
      entityType: 'tool',
      entityId: 'focus',
      label: 'focus',
      icon: 'timer',
      color: '#F5B731',
      sortOrder: 2,
    },
    {
      id: 'slot-3',
      entityType: 'tool',
      entityId: 'budget',
      label: 'budget',
      icon: 'wallet',
      color: '#6BD968',
      sortOrder: 3,
    },
  ];

  const bottomSlots = $derived(
    workspaceStore.bottomBarItems.length > 0
      ? workspaceStore.bottomBarItems
      : FALLBACK_BOTTOM_BAR,
  );

  const searchSlotActive = $derived(
    workspaceStore.activeTab?.target.kind === 'tool' &&
      workspaceStore.activeTab.target.toolId === 'search',
  );
  const searchToolConfig = $derived(workspaceStore.getToolConfig('search'));

  const desktopPinnedItems = $derived.by(() => {
    const bottomKeys = new Set(bottomSlots.map((s) => `${s.entityType}:${s.entityId}`));
    return workspaceStore.pinnedItems.filter(
      (item) =>
        !bottomKeys.has(`${item.entityType}:${item.entityId}`) &&
        !(item.entityType === 'tool' && item.entityId === 'search'),
    );
  });

  function openPinned(item: PinnedItemDto, openInNewTab = false) {
    appStore.showPinnedSheet = false;
    if (!appStore.isDesktop) {
      appStore.showSpaceDrawer = false;
    }
    if (item.entityType === 'tool') {
      workspaceStore.navigateTo(
        {
          kind: 'tool',
          toolId: item.entityId as ToolId,
        },
        openInNewTab,
      );
    } else if (item.entityType === 'object_type') {
      workspaceStore.navigateTo(
        {
          kind: 'object_type',
          objectType: item.entityId as ObjectType,
        },
        openInNewTab,
      );
    } else if (item.entityType === 'project') {
      workspaceStore.navigateTo({ kind: 'project', projectId: item.entityId }, openInNewTab);
    } else if (item.entityType === 'tag') {
      workspaceStore.navigateTo({ kind: 'tag', tagId: item.entityId }, openInNewTab);
    } else if (item.entityType === 'collection') {
      workspaceStore.navigateTo({ kind: 'collection', collectionId: item.entityId }, openInNewTab);
    } else if (item.entityType === 'object') {
      workspaceStore.openObjectEditor(item.entityId);
    }
  }

  function pinnedLabel(item: PinnedItemDto): string {
    if (item.entityType === 'tool') return i18n.t(`tool.${item.entityId}`);
    if (item.entityType === 'object_type') return i18n.t(`type.${item.entityId}`);
    return item.label;
  }

  function pinnedColor(item: PinnedItemDto): string {
    if (item.entityType === 'tool') {
      return workspaceStore.getToolConfig(item.entityId).color;
    }
    if (item.color) return item.color;
    if (item.entityType === 'object_type') {
      return getDefaultTypeColor(item.entityId as ObjectType);
    }
    return '#FF7A00';
  }

  function pinnedIcon(item: PinnedItemDto): string {
    if (item.entityType === 'tool') {
      return workspaceStore.getToolConfig(item.entityId).icon;
    }
    if (item.icon) return item.icon;
    return 'pin';
  }

  function isPinnedActive(item: PinnedItemDto): boolean {
    const t = workspaceStore.activeTab?.target;
    if (!t) return false;
    if (item.entityType === 'tool' && t.kind === 'tool') return t.toolId === item.entityId;
    if (item.entityType === 'object_type' && t.kind === 'object_type') return t.objectType === item.entityId;
    if (item.entityType === 'project' && t.kind === 'project') return t.projectId === item.entityId;
    if (item.entityType === 'tag' && t.kind === 'tag') return t.tagId === item.entityId;
    if (item.entityType === 'collection' && t.kind === 'collection') return t.collectionId === item.entityId;
    return false;
  }

  function handlePinDragOver(e: DragEvent) {
    e.preventDefault();
    pinDropActive = true;
  }

  function handleRailDragLeave(e: DragEvent) {
    const next = e.relatedTarget as Node | null;
    if (!next || !(e.currentTarget as HTMLElement).contains(next)) {
      pinDropActive = false;
    }
  }

  async function handlePinDrop(e: DragEvent) {
    e.preventDefault();
    pinDropActive = false;

    const pinJson = e.dataTransfer?.getData('application/x-intime-pin');
    if (pinJson) {
      try {
        const parsed = JSON.parse(pinJson) as { entityType: PinnedEntityType; entityId: string };
        if (parsed?.entityType && parsed?.entityId) {
          await workspaceStore.pinEntity(parsed.entityType, parsed.entityId);
          return;
        }
      } catch {
        // ignore invalid payload
      }
    }

    const objIdsJson = e.dataTransfer?.getData('application/x-intime-objects');
    if (objIdsJson) {
      try {
        const ids = JSON.parse(objIdsJson) as string[];
        for (const id of ids) {
          await workspaceStore.pinEntity('object', id);
        }
      } catch {
        // ignore invalid payload
      }
    }
  }

  function handlePinnedItemDragStart(e: DragEvent, item: PinnedItemDto) {
    e.dataTransfer?.setData('application/x-intime-pinned-id', item.id);
    e.dataTransfer?.setData(
      'application/x-intime-pin',
      JSON.stringify({ entityType: item.entityType, entityId: item.entityId }),
    );
    setCompactDragImage(e, pinnedLabel(item), pinnedColor(item));
  }

  async function handleDropOnPinnedItem(e: DragEvent, targetItem: PinnedItemDto) {
    e.preventDefault();
    e.stopPropagation();
    dragOverPinnedId = null;
    pinDropActive = false;

    const draggedBottomSlot = e.dataTransfer?.getData('application/x-intime-bottom-slot');
    if (draggedBottomSlot !== undefined && draggedBottomSlot !== '') {
      const slotIdx = Number(draggedBottomSlot);
      if (!Number.isNaN(slotIdx)) {
        await workspaceStore.swapPinnedWithBottomBar(targetItem.id, slotIdx);
        return;
      }
    }

    const draggedPinnedId = e.dataTransfer?.getData('application/x-intime-pinned-id');
    if (draggedPinnedId && draggedPinnedId !== targetItem.id) {
      const list = [...workspaceStore.pinnedItems];
      const fromIdx = list.findIndex((p) => p.id === draggedPinnedId);
      const toIdx = list.findIndex((p) => p.id === targetItem.id);
      if (fromIdx >= 0 && toIdx >= 0) {
        const [moved] = list.splice(fromIdx, 1);
        list.splice(toIdx, 0, moved);
        await workspaceStore.reorderPinned(list.map((p) => p.id));
        return;
      }
    }

    await handlePinDrop(e);
  }

  function handleBottomSlotDragStart(e: DragEvent, slotIndex: number, item: PinnedItemDto) {
    e.dataTransfer?.setData('application/x-intime-bottom-slot', String(slotIndex));
    e.dataTransfer?.setData(
      'application/x-intime-pin',
      JSON.stringify({ entityType: item.entityType, entityId: item.entityId }),
    );
    setCompactDragImage(e, pinnedLabel(item), pinnedColor(item));
  }

  async function handleDropOnBottomSlot(e: DragEvent, slotIndex: number) {
    e.preventDefault();
    e.stopPropagation();
    dragOverBottomSlot = null;
    pinDropActive = false;

    const draggedPinnedId = e.dataTransfer?.getData('application/x-intime-pinned-id');
    if (draggedPinnedId) {
      await workspaceStore.swapPinnedWithBottomBar(draggedPinnedId, slotIndex);
      return;
    }

    const draggedSlotStr = e.dataTransfer?.getData('application/x-intime-bottom-slot');
    if (draggedSlotStr !== undefined && draggedSlotStr !== '') {
      const srcIdx = Number(draggedSlotStr);
      if (!Number.isNaN(srcIdx) && srcIdx !== slotIndex) {
        const srcItem = bottomSlots[srcIdx];
        const dstItem = bottomSlots[slotIndex];
        if (srcItem && dstItem) {
          await workspaceStore.setBottomBarSlot(slotIndex, srcItem.entityType, srcItem.entityId);
          await workspaceStore.setBottomBarSlot(srcIdx, dstItem.entityType, dstItem.entityId);
        }
        return;
      }
    }

    const pinJson = e.dataTransfer?.getData('application/x-intime-pin');
    if (pinJson) {
      try {
        const parsed = JSON.parse(pinJson) as { entityType: PinnedEntityType; entityId: string };
        if (parsed?.entityType && parsed?.entityId) {
          await workspaceStore.setBottomBarSlot(slotIndex, parsed.entityType, parsed.entityId);
          return;
        }
      } catch {
        // ignore invalid payload
      }
    }
  }
</script>

{#if appStore.isDesktop}
  <!-- Desktop / Tablet Permanent Vertical Pinned Rail (56px, #000000, borderless icons, left+right accent glow on drag) -->
  <nav
    aria-label={i18n.t('nav.pinned')}
    ondragover={handlePinDragOver}
    ondragleave={handleRailDragLeave}
    ondrop={handlePinDrop}
    style={pinDropActive
      ? 'background-color: color-mix(in srgb, var(--accent) 14%, #000); border-color: color-mix(in srgb, var(--accent) 52%, #000);'
      : 'background-color: var(--bg-base); border-color: var(--border-default);'}
    class="relative w-[56px] h-full flex flex-col items-center justify-between py-3 shrink-0 select-none transition-colors {appStore.showSpaceDrawer
      ? '-ml-px'
      : ''} {pinDropActive ? 'z-20 border-l border-r' : appStore.showSpaceDrawer ? 'border-l border-r' : 'border-r'}"
  >
    <div class="w-full flex-1 min-h-0 flex flex-col items-center gap-1.5 overflow-y-auto px-1.5 no-scrollbar">
      <!-- Toggle Left Space Sidebar -->
      <button
        type="button"
        onclick={() => (appStore.showSpaceDrawer = !appStore.showSpaceDrawer)}
        aria-label={i18n.t('nav.space')}
        title={i18n.t('nav.space')}
        class="h-10 w-10 rounded-[12px] inline-flex items-center justify-center text-[var(--text-secondary)] hover:bg-[var(--surface-card)] hover:text-[var(--text-primary)] transition-colors shrink-0"
      >
        {#if appStore.showSpaceDrawer}
          <UI_ICONS.PanelLeftClose size={19} />
        {:else}
          <UI_ICONS.PanelLeftOpen size={19} />
        {/if}
      </button>

      <div class="w-6 border-t border-[var(--border-default)] my-0.5 shrink-0"></div>

      <!-- 4 Primary Navigation Slots (swappable with Pinned & Drawer) -->
      {#each bottomSlots as slot, idx (slot.id + '-' + idx)}
        {@const active = isPinnedActive(slot)}
        {@const col = pinnedColor(slot)}
        <button
          type="button"
          draggable="true"
          ondragstart={(e) => handleBottomSlotDragStart(e, idx, slot)}
          ondragover={(e) => {
            e.preventDefault();
            pinDropActive = true;
            dragOverBottomSlot = idx;
          }}
          ondragleave={() => (dragOverBottomSlot = null)}
          ondrop={(e) => handleDropOnBottomSlot(e, idx)}
          onclick={(e) => openPinned(slot, e.ctrlKey || e.metaKey)}
          onauxclick={(e) => {
            if (e.button === 1) {
              e.preventDefault();
              openPinned(slot, true);
            }
          }}
          title={pinnedLabel(slot)}
          style={active
            ? `background-color: color-mix(in srgb, ${col} 18%, #000); color: ${col};`
            : undefined}
          class="h-10 w-10 rounded-[12px] inline-flex items-center justify-center transition-colors shrink-0 {dragOverBottomSlot === idx
            ? 'ring-2 ring-[var(--accent)] scale-105'
            : ''} {active
            ? ''
            : 'text-[var(--text-secondary)] hover:bg-[var(--surface-card)] hover:text-[var(--text-primary)]'}"
        >
          <AppIcon name={pinnedIcon(slot)} size={19} color={active ? col : undefined} />
        </button>
      {/each}

      {#if desktopPinnedItems.length > 0}
        <div class="w-6 border-t border-[var(--border-default)] my-0.5 shrink-0"></div>

        {#each desktopPinnedItems as item (item.id)}
          {@const active = isPinnedActive(item)}
          {@const col = pinnedColor(item)}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="relative group rounded-[12px] transition-transform shrink-0 {dragOverPinnedId === item.id ? 'ring-2 ring-[var(--accent)] scale-105' : ''}"
            ondragover={(e) => {
              e.preventDefault();
              pinDropActive = true;
              dragOverPinnedId = item.id;
            }}
            ondragleave={() => (dragOverPinnedId = null)}
            ondrop={(e) => handleDropOnPinnedItem(e, item)}
          >
            <button
              type="button"
              draggable="true"
              ondragstart={(e) => handlePinnedItemDragStart(e, item)}
              onclick={(e) => openPinned(item, e.ctrlKey || e.metaKey)}
              onauxclick={(e) => {
                if (e.button === 1) {
                  e.preventDefault();
                  openPinned(item, true);
                }
              }}
              oncontextmenu={(e) => {
                e.preventDefault();
                workspaceStore.unpinEntity(item.entityType, item.entityId);
              }}
              title={pinnedLabel(item)}
              style={active
                ? `background-color: color-mix(in srgb, ${col} 18%, #000); color: ${col};`
                : undefined}
              class="h-10 w-10 rounded-[12px] flex items-center justify-center transition-colors {active
                ? ''
                : 'text-[var(--text-secondary)] hover:bg-[var(--surface-card)] hover:text-[var(--text-primary)]'}"
            >
              <AppIcon name={pinnedIcon(item)} size={19} color={active ? col : undefined} />
            </button>
            <button
              type="button"
              onclick={(e) => {
                e.stopPropagation();
                workspaceStore.unpinEntity(item.entityType, item.entityId);
              }}
              aria-label={i18n.t('nav.unpin')}
              class="hidden group-hover:flex absolute -top-1 -right-1 h-4 w-4 rounded-full bg-[var(--surface-popover)] border border-[var(--border-default)] text-[10px] text-[var(--text-secondary)] hover:text-white items-center justify-center"
            >
              ×
            </button>
          </div>
        {/each}
      {/if}
    </div>

    <!-- Bottom Anchored Search -->
    <button
      type="button"
      onclick={(e) => workspaceStore.navigateTo({ kind: 'tool', toolId: 'search' }, e.ctrlKey || e.metaKey)}
      onauxclick={(e) => {
        if (e.button === 1) {
          e.preventDefault();
          workspaceStore.navigateTo({ kind: 'tool', toolId: 'search' }, true);
        }
      }}
      aria-label={i18n.t('tool.search')}
      title={i18n.t('tool.search')}
      style={searchSlotActive
        ? `background-color: color-mix(in srgb, ${searchToolConfig.color} 18%, #000); color: ${searchToolConfig.color};`
        : undefined}
      class="mt-2 h-10 w-10 rounded-[12px] inline-flex items-center justify-center transition-colors shrink-0 {searchSlotActive
        ? ''
        : 'text-[var(--text-secondary)] hover:bg-[var(--surface-card)] hover:text-[var(--text-primary)]'}"
    >
      <UI_ICONS.Search size={19} />
    </button>
  </nav>
{:else}
  <!-- Mobile Pinned Slide-Up Sheet: flush with bottom bar (no seam), 5-col swappable free grid, DB colors -->
  {#if appStore.showPinnedSheet}
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="fixed inset-0 z-40 bg-black/60"
      onclick={() => (appStore.showPinnedSheet = false)}
    ></div>
    <section
      aria-label={i18n.t('nav.pinned')}
      ondragover={handlePinDragOver}
      ondragleave={() => (pinDropActive = false)}
      ondrop={handlePinDrop}
      class="fixed left-0 right-0 bottom-[54px] z-[45] rounded-t-[20px] bg-[var(--bg-base)] border-t border-b-0 px-4 pt-2.5 pb-6 max-h-[60vh] overflow-y-auto animate-sheet-up transition-colors {pinDropActive
        ? 'border-[var(--accent)]'
        : 'border-[var(--border-default)]'}"
    >
      <div class="mx-auto mb-3 h-1 w-10 rounded-full bg-[var(--border-default)]"></div>
      <div class="flex items-center justify-between mb-4 gap-2">
        <h2 class="font-headline text-[18px] font-semibold text-[var(--text-primary)]">
          {i18n.t('nav.pinned')}
        </h2>
        <span class="text-[11px] text-[var(--text-secondary)] truncate">{i18n.t('nav.pinned_hint')}</span>
      </div>

      {#if workspaceStore.pinnedItems.length === 0}
        <p class="text-xs text-[var(--text-secondary)] text-center py-6">
          {i18n.t('nav.pinned_hint')}
        </p>
      {:else}
        <div class="grid grid-cols-5 gap-x-2 gap-y-4 text-center">
          {#each workspaceStore.pinnedItems as item (item.id)}
            {@const col = pinnedColor(item)}
            {@const active = isPinnedActive(item)}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div
              class="relative group flex flex-col items-center gap-1.5 min-w-0 rounded-[16px] transition-transform {dragOverPinnedId === item.id ? 'scale-105 ring-2 ring-[var(--accent)] p-0.5' : ''}"
              ondragover={(e) => {
                e.preventDefault();
                dragOverPinnedId = item.id;
              }}
              ondragleave={() => (dragOverPinnedId = null)}
              ondrop={(e) => handleDropOnPinnedItem(e, item)}
            >
              <button
                type="button"
                draggable="true"
                ondragstart={(e) => handlePinnedItemDragStart(e, item)}
                onclick={() => openPinned(item)}
                oncontextmenu={(e) => {
                  e.preventDefault();
                  workspaceStore.unpinEntity(item.entityType, item.entityId);
                }}
                class="inline-flex h-13 w-13 items-center justify-center rounded-[16px] transition-transform active:scale-95 {active
                  ? 'ring-2 ring-[var(--accent)]'
                  : ''}"
                style="background-color: color-mix(in srgb, {col} 18%, #000); color: {col};"
              >
                <AppIcon name={pinnedIcon(item)} size={25} color={col} />
              </button>
              <span class="text-[11.5px] font-medium text-[var(--text-primary)] truncate w-full px-0.5">
                {pinnedLabel(item)}
              </span>
            </div>
          {/each}
        </div>
      {/if}
    </section>
  {/if}

  <!-- Mobile Bottom Navigation Bar: pure #000000, large icons, DB color on active, swappable slots -->
  <nav
    ondragover={handlePinDragOver}
    ondragleave={() => (pinDropActive = false)}
    ondrop={handlePinDrop}
    aria-label={i18n.t('nav.tools')}
    class="fixed bottom-0 inset-x-0 h-14 px-6 bg-[var(--bg-base)] flex items-center justify-between z-50 select-none transition-colors {pinDropActive
      ? 'ring-2 ring-[var(--accent)] bg-[var(--accent-tint)]/25'
      : ''}"
  >
    {#each bottomSlots as item, slotIdx (item.id)}
      {@const active = isPinnedActive(item)}
      {@const col = pinnedColor(item)}
      <button
        type="button"
        draggable="true"
        ondragstart={(e) => handleBottomSlotDragStart(e, slotIdx, item)}
        ondragover={(e) => {
          e.preventDefault();
          dragOverBottomSlot = slotIdx;
        }}
        ondragleave={() => (dragOverBottomSlot = null)}
        ondrop={(e) => handleDropOnBottomSlot(e, slotIdx)}
        aria-label={pinnedLabel(item)}
        onclick={() => openPinned(item)}
        class="inline-flex h-11 w-11 items-center justify-center rounded-xl transition-all {dragOverBottomSlot === slotIdx
          ? 'ring-2 ring-[var(--accent)] scale-110 bg-[var(--surface-card)]'
          : active
            ? ''
            : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
        style={active ? `color: ${col};` : ''}
      >
        <AppIcon
          name={pinnedIcon(item)}
          size={active ? 27 : 25}
          color={active ? col : 'currentColor'}
          class={active ? 'stroke-[2.25]' : ''}
        />
      </button>
    {/each}
    <button
      type="button"
      onclick={() => (appStore.showPinnedSheet = !appStore.showPinnedSheet)}
      aria-label={i18n.t('nav.pinned')}
      class="inline-flex h-11 w-11 items-center justify-center transition-colors {appStore.showPinnedSheet
        ? 'text-[var(--accent)]'
        : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
    >
      <UI_ICONS.ChevronUp
        size={25}
        class="transition-transform {appStore.showPinnedSheet ? 'rotate-180' : ''}"
      />
    </button>
  </nav>
{/if}
