<script lang="ts">
  import type { ObjectType } from '$lib/domain/types';
  import { appStore } from '$lib/application/appStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { ipc } from '$lib/infrastructure/ipc';
  import { UI_ICONS } from '$lib/infrastructure/icons';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';
  import ObjectSearchPickerModal from '$lib/presentation/modals/ObjectSearchPickerModal.svelte';

  interface Props {
    anchorObjectId?: string | null;
    existingLinkedIds?: string[];
    onCreated?: () => void;
    onLinked?: () => void;
  }

  let {
    anchorObjectId = null,
    existingLinkedIds = [],
    onCreated,
    onLinked,
  }: Props = $props();

  let menuOpen = $state(false);
  let expanded = $state(false);
  let relationMode = $state<'parent' | 'child'>('child');
  let showSearchPicker = $state(false);

  interface SpeedDialItem {
    type: ObjectType;
    icon: string;
    color: string;
    bg: string;
    border: string;
  }

  const PRIMARY_ITEMS: SpeedDialItem[] = [
    { type: 'task', icon: 'check-square', color: '#F5B731', bg: '#2B220B', border: 'rgba(245, 183, 49, 0.4)' },
    { type: 'note', icon: 'sticky-note', color: '#8E8E93', bg: '#202020', border: 'rgba(142, 142, 147, 0.45)' },
    { type: 'transaction', icon: 'banknote', color: '#6BD968', bg: '#182A16', border: 'rgba(107, 217, 104, 0.35)' },
    { type: 'file', icon: 'paperclip', color: '#A78BFA', bg: '#231830', border: 'rgba(167, 139, 250, 0.4)' },
    { type: 'link', icon: 'link-2', color: '#4B8BFF', bg: '#142238', border: 'rgba(75, 139, 255, 0.4)' },
    { type: 'significant_date', icon: 'calendar-heart', color: '#F87171', bg: '#2D1414', border: 'rgba(248, 113, 113, 0.4)' },
  ];

  const EXTRA_ITEMS: SpeedDialItem[] = [
    { type: 'habit', icon: 'flame', color: 'var(--accent)', bg: 'var(--accent-tint)', border: 'color-mix(in srgb, var(--accent) 45%, transparent)' },
    { type: 'person', icon: 'user', color: '#F5F5F5', bg: 'rgba(245, 245, 245, 0.16)', border: 'rgba(245, 245, 245, 0.65)' },
    { type: 'meeting', icon: 'users', color: '#A78BFA', bg: '#231830', border: 'rgba(167, 139, 250, 0.4)' },
    { type: 'voice_note', icon: 'mic', color: '#F87171', bg: '#2D1414', border: 'rgba(248, 113, 113, 0.4)' },
    { type: 'book', icon: 'book-open', color: '#D97706', bg: '#2B220B', border: 'rgba(217, 119, 6, 0.4)' },
    { type: 'secret', icon: 'lock', color: '#8E8E93', bg: '#202020', border: 'rgba(142, 142, 147, 0.45)' },
  ];

  function closeMenu() {
    menuOpen = false;
    expanded = false;
  }

  async function openCreateObject(type: ObjectType) {
    closeMenu();
    await workspaceStore.createAndOpenObject(type, {
      relationMode,
      anchorObjectId,
      defaultToInbox: Boolean(anchorObjectId),
    });
    onCreated?.();
  }

  function openCreateProject() {
    closeMenu();
    appStore.activeModal = {
      kind: 'create_project',
      parentProjectId: workspaceStore.activeProject?.id ?? null,
      fromSelection: workspaceStore.isSelectionMode,
    };
  }

  async function handleLinkExisting(selectedIds: string[]) {
    if (!anchorObjectId || selectedIds.length === 0) return;
    for (const sid of selectedIds) {
      if (relationMode === 'parent') {
        await ipc.linkObjectRelation(sid, anchorObjectId);
      } else {
        await ipc.linkObjectRelation(anchorObjectId, sid);
      }
    }
    await Promise.all([workspaceStore.refreshMeta(), workspaceStore.refreshActiveFeed()]);
    onLinked?.();
  }
</script>

{#if menuOpen}
  <!-- Scrim Overlay + Speed-Dial Menu (+ optional Parent/Child selector & Existing Object Search when inside an Object) -->
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    onclick={closeMenu}
    class="fixed inset-0 z-50 bg-black/55 backdrop-blur-md flex flex-col justify-end px-4 md:px-8 pb-18 md:pb-8"
  >
    <div
      class="w-full flex items-end {anchorObjectId ? 'justify-between' : 'justify-end'} gap-4 mb-3 md:mb-5"
      onclick={(e) => e.stopPropagation()}
    >
      {#if anchorObjectId}
        <!-- Left column inside an Object: "Куди додавати?" Parent / Child pills -->
        <div class="flex flex-col items-start gap-2 md:gap-3 pb-1">
          <span class="text-[12px] md:text-[16px] text-[#9A9EA7] px-1">
            {i18n.t('relations.where_to_add')}
          </span>
          <button
            type="button"
            onclick={() => (relationMode = 'parent')}
            class="inline-flex items-center gap-2 md:gap-3 rounded-full px-3.5 py-2 md:px-6 md:py-3.5 text-[13px] md:text-[18px] font-medium border transition-colors {relationMode === 'parent'
              ? 'bg-[var(--accent-tint)] border-[var(--accent)] text-[var(--accent)]'
              : 'bg-[#18181A]/90 border-[#3A3A3C] text-[#9A9EA7] hover:text-white'}"
          >
            <UI_ICONS.CornerUpLeft size={appStore.isDesktop ? 20 : 14} />
            <span>{i18n.t('relations.as_parent')}</span>
          </button>
          <button
            type="button"
            onclick={() => (relationMode = 'child')}
            class="inline-flex items-center gap-2 md:gap-3 rounded-full px-3.5 py-2 md:px-6 md:py-3.5 text-[13px] md:text-[18px] font-medium border transition-colors {relationMode === 'child'
              ? 'bg-[var(--accent-tint)] border-[var(--accent)] text-[var(--accent)]'
              : 'bg-[#18181A]/90 border-[#3A3A3C] text-[#9A9EA7] hover:text-white'}"
          >
            <UI_ICONS.CornerDownRight size={appStore.isDesktop ? 20 : 14} />
            <span>{i18n.t('relations.as_child')}</span>
          </button>
        </div>
      {/if}

      <div
        role="menu"
        tabindex="-1"
        aria-label={i18n.t('common.create')}
        class="flex flex-col items-end gap-2.5 md:gap-3.5 max-h-[75vh] overflow-y-auto pr-0.5 ml-auto"
      >
        {#if workspaceStore.isSelectionMode && !anchorObjectId}
          <button
            type="button"
            role="menuitem"
            onclick={openCreateProject}
            class="group flex items-center gap-3 md:gap-4"
          >
            <span class="text-[14.5px] md:text-[20px] font-medium text-[var(--accent)]">
              {i18n.t('nav.new_subproject')}
            </span>
            <span
              class="inline-flex h-11 w-11 md:h-16 md:w-16 items-center justify-center rounded-full border"
              style="background: var(--accent-tint); color: var(--accent); border-color: color-mix(in srgb, var(--accent) 45%, transparent);"
            >
              <UI_ICONS.FolderPlus size={appStore.isDesktop ? 28 : 20} />
            </span>
          </button>
        {/if}

        {#each PRIMARY_ITEMS as item (item.type)}
          <button
            type="button"
            role="menuitem"
            onclick={() => void openCreateObject(item.type)}
            class="group flex items-center gap-3 md:gap-4"
          >
            <span class="text-[14.5px] md:text-[20px] font-medium text-[var(--text-primary)] group-hover:opacity-85 transition-opacity">
              {i18n.t(`type.${item.type}`)}
            </span>
            <span
              class="inline-flex h-11 w-11 md:h-16 md:w-16 items-center justify-center rounded-full border transition-transform group-active:scale-95"
              style="background: {item.bg}; color: {item.color}; border-color: {item.border};"
            >
              <AppIcon name={item.icon} size={appStore.isDesktop ? 28 : 20} color={item.color} />
            </span>
          </button>
        {/each}

        {#if expanded}
          <div
            aria-hidden="true"
            class="w-44 md:w-64 h-px my-1 bg-gradient-to-r from-transparent via-[#8E8E93]/45 to-transparent"
          ></div>

          {#each EXTRA_ITEMS as item (item.type)}
            <button
              type="button"
              role="menuitem"
              onclick={() => void openCreateObject(item.type)}
              class="group flex items-center gap-3 md:gap-4"
            >
              <span class="text-[14.5px] md:text-[20px] font-medium text-[var(--text-primary)] group-hover:opacity-85 transition-opacity">
                {i18n.t(`type.${item.type}`)}
              </span>
              <span
                class="inline-flex h-11 w-11 md:h-16 md:w-16 items-center justify-center rounded-full border transition-transform group-active:scale-95"
                style="background: {item.bg}; color: {item.color}; border-color: {item.border};"
              >
                <AppIcon name={item.icon} size={appStore.isDesktop ? 28 : 20} color={item.color} />
              </span>
            </button>
          {/each}
        {/if}
      </div>
    </div>

    <!-- Bottom Action Row -->
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      onclick={(e) => e.stopPropagation()}
      class="w-full flex items-center {anchorObjectId ? 'justify-between' : 'justify-end'} gap-3"
    >
      {#if anchorObjectId}
        <!-- Left: Circular Search Button + "Существующий объект" -->
        <button
          type="button"
          onclick={() => {
            closeMenu();
            showSearchPicker = true;
          }}
          class="flex items-center gap-2.5 md:gap-4 text-left group"
        >
          <span class="inline-flex h-12 w-12 md:h-16 md:w-16 items-center justify-center rounded-full bg-[#18181A] border border-[#3A3A3C] text-[#E5E5EA] group-hover:border-[var(--accent)] group-hover:text-[var(--accent)] transition-colors shrink-0">
            <UI_ICONS.Search size={appStore.isDesktop ? 28 : 20} />
          </span>
          <span class="text-[13px] md:text-[18px] font-medium leading-tight text-[#E5E5EA] group-hover:text-white max-w-[100px] md:max-w-[160px]">
            {i18n.t('relations.existing_object')}
          </span>
        </button>
      {/if}

      <div class="flex items-center gap-3 md:gap-4 ml-auto">
        <button
          type="button"
          aria-expanded={expanded}
          onclick={() => (expanded = !expanded)}
          class="inline-flex items-center gap-2 md:gap-3 transition-colors {expanded
            ? 'text-[var(--accent)]'
            : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'}"
        >
          <span class="text-[13px] md:text-[17px] font-medium">
            {expanded ? i18n.t('common.hide') : i18n.t('common.more')}
          </span>
          <span
            class="inline-flex h-10 w-10 md:h-14 md:w-14 items-center justify-center rounded-full border transition-colors"
            style={expanded
              ? 'background: var(--accent-tint); border-color: color-mix(in srgb, var(--accent) 45%, transparent); color: var(--accent);'
              : 'background: var(--surface-popover); border-color: var(--border-default);'}
          >
            <UI_ICONS.MoreHorizontal size={appStore.isDesktop ? 24 : 16} />
          </span>
        </button>

        <button
          type="button"
          onclick={closeMenu}
          aria-label={i18n.t('common.close')}
          class="inline-flex h-14 w-14 md:h-[72px] md:w-[72px] items-center justify-center rounded-full bg-[var(--accent-tint)] text-[var(--accent)] border transition-transform active:scale-95"
          style="border-color: color-mix(in srgb, var(--accent) 50%, transparent);"
        >
          <UI_ICONS.X size={appStore.isDesktop ? 34 : 26} strokeWidth={2.25} />
        </button>
      </div>
    </div>
  </div>
{:else}
  <!-- Closed Floating Action Button (+): accent-tint fill + accent icon + subtle accent border -->
  <button
    type="button"
    onclick={() => (menuOpen = true)}
    aria-label={i18n.t('common.create')}
    class="fixed right-4 md:right-8 bottom-18 md:bottom-8 z-30 h-14 w-14 md:h-[72px] md:w-[72px] rounded-full bg-[var(--accent-tint)] text-[var(--accent)] border flex items-center justify-center transition-transform active:scale-95 hover:brightness-115"
    style="border-color: color-mix(in srgb, var(--accent) 50%, transparent);"
  >
    <UI_ICONS.Plus size={appStore.isDesktop ? 34 : 27} strokeWidth={2.25} />
  </button>
{/if}

{#if showSearchPicker && anchorObjectId}
  <ObjectSearchPickerModal
    excludeObjectId={anchorObjectId}
    {existingLinkedIds}
    onConfirm={handleLinkExisting}
    onClose={() => (showSearchPicker = false)}
  />
{/if}
