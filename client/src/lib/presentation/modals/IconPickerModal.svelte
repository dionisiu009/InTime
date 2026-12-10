<script lang="ts">
  import { untrack } from 'svelte';
  import { appStore } from '$lib/application/appStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { ACCENT_SWATCHES, EMOJI_CATALOG, ICON_CATALOG } from '$lib/infrastructure/icons';
  import { ipc } from '$lib/infrastructure/ipc';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';

  interface Props {
    target: 'project' | 'object';
    targetId: string;
    currentIcon: string | null;
    currentColor: string | null;
    currentTitle?: string;
  }

  let { target, targetId, currentIcon, currentColor, currentTitle }: Props = $props();

  let tab = $state<'icons' | 'emojis'>('icons');
  let query = $state('');
  let selectedIcon = $state<string | null>(untrack(() => currentIcon));
  let selectedColor = $state<string | null>(untrack(() => currentColor));
  let projectTitle = $state<string>(
    untrack(
      () =>
        currentTitle ??
        (target === 'project'
          ? (workspaceStore.projects.find((p) => p.id === targetId)?.title ?? '')
          : ''),
    ),
  );
  let openCategory = $state<string | null>('work');
  let titleSaveTimer: ReturnType<typeof setTimeout> | null = null;

  const CATEGORIES = ['work', 'finance', 'objects', 'lifestyle', 'tech'] as const;

  const filteredIcons = $derived(
    ICON_CATALOG.filter((item) => {
      if (!query.trim()) return true;
      const q = query.toLowerCase();
      return item.name.includes(q) || item.tags.some((t) => t.includes(q));
    }),
  );

  const filteredEmojis = $derived(
    EMOJI_CATALOG.filter((item) => {
      if (!query.trim()) return true;
      return item.keywords.includes(query.toLowerCase()) || item.emoji.includes(query);
    }),
  );

  async function persistChanges() {
    if (titleSaveTimer) {
      clearTimeout(titleSaveTimer);
      titleSaveTimer = null;
    }
    try {
      if (target === 'project') {
        const trimmedTitle = projectTitle.trim();
        await ipc.updateProject({
          id: targetId,
          ...(trimmedTitle ? { title: trimmedTitle } : {}),
          icon: selectedIcon,
          color: selectedColor,
        });
        await Promise.all([workspaceStore.refreshMeta(), workspaceStore.refreshActiveFeed()]);
      } else {
        await workspaceStore.updateObject({
          id: targetId,
          customIcon: selectedIcon,
          accentColor: selectedColor,
        });
      }
    } catch (err) {
      appStore.showError(err);
    }
  }

  function scheduleTitleSave() {
    if (target !== 'project') return;
    if (titleSaveTimer) clearTimeout(titleSaveTimer);
    titleSaveTimer = setTimeout(() => {
      void persistChanges();
    }, 250);
  }

  function selectColor(sw: string) {
    selectedColor = sw;
    void persistChanges();
  }

  function selectIcon(name: string) {
    selectedIcon = name;
    void persistChanges();
  }

  function pickRandom() {
    const randIcon = ICON_CATALOG[Math.floor(Math.random() * ICON_CATALOG.length)];
    const randColor = ACCENT_SWATCHES[Math.floor(Math.random() * ACCENT_SWATCHES.length)];
    selectedIcon = randIcon.name;
    selectedColor = randColor;
    void persistChanges();
  }

  function resetSelection() {
    selectedIcon = null;
    selectedColor = null;
    void persistChanges();
  }

  async function saveAndClose() {
    await persistChanges();
    appStore.activeModal = null;
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="fixed inset-0 z-[65] bg-black/75 flex items-center justify-center p-4"
  onclick={() => void saveAndClose()}
>
  <div
    class="w-full max-w-md rounded-[16px] bg-[var(--surface-popover)] border border-[var(--border-default)] p-5 flex flex-col gap-3 max-h-[88vh] animate-modal-pop"
    onclick={(e) => e.stopPropagation()}
  >
    <div class="flex items-center justify-between">
      <h2 class="font-headline text-lg font-semibold">{i18n.t('icon_picker.title')}</h2>
      <button type="button" onclick={() => void saveAndClose()} class="text-sm text-[var(--text-secondary)] hover:text-[var(--text-primary)]">✕</button>
    </div>

    {#if target === 'project'}
      <div class="flex items-center gap-2.5">
        <span
          class="inline-flex h-10 w-10 items-center justify-center rounded-[10px] shrink-0"
          style="background-color: color-mix(in srgb, {selectedColor ?? '#FF7A00'} 18%, #000); color: {selectedColor ?? '#FF7A00'};"
        >
          <AppIcon name={selectedIcon ?? 'folder'} size={18} />
        </span>
        <input
          type="text"
          bind:value={projectTitle}
          oninput={scheduleTitleSave}
          onkeydown={(e) => {
            if (e.key === 'Enter') void saveAndClose();
          }}
          placeholder={i18n.t('budget.node_name')}
          class="flex-1 min-w-0 rounded-[10px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3 py-2 text-sm text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent)]"
        />
      </div>
    {/if}

    <input
      type="text"
      bind:value={query}
      placeholder={i18n.t('icon_picker.search_placeholder')}
      class="w-full rounded-[10px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3 py-2 text-sm text-[var(--text-primary)]"
    />

    <!-- Color swatches -->
    <div class="flex items-center justify-between gap-2">
      <span class="text-xs text-[var(--text-secondary)]">{i18n.t('icon_picker.color')}</span>
      <div class="flex items-center gap-1.5">
        {#each ACCENT_SWATCHES as sw}
          <button
            type="button"
            onclick={() => selectColor(sw)}
            aria-label={sw}
            class="h-6 w-6 rounded-full transition-transform {selectedColor === sw ? 'scale-115 ring-2 ring-white' : ''}"
            style="background-color: {sw};"
          ></button>
        {/each}
      </div>
    </div>

    <!-- Tabs + Random/Reset -->
    <div class="flex items-center justify-between gap-2">
      <div class="inline-flex rounded-full bg-[var(--bg-base)] border border-[var(--border-default)] p-0.5 text-xs">
        <button
          type="button"
          onclick={() => (tab = 'icons')}
          class="rounded-full px-3 py-1 {tab === 'icons' ? 'bg-[var(--accent-tint)] text-[var(--accent)]' : 'text-[var(--text-secondary)]'}"
        >
          {i18n.t('icon_picker.tab_icons')}
        </button>
        <button
          type="button"
          onclick={() => (tab = 'emojis')}
          class="rounded-full px-3 py-1 {tab === 'emojis' ? 'bg-[var(--accent-tint)] text-[var(--accent)]' : 'text-[var(--text-secondary)]'}"
        >
          {i18n.t('icon_picker.tab_emojis')}
        </button>
      </div>
      <div class="flex gap-1.5 text-xs">
        <button type="button" onclick={pickRandom} class="rounded-[8px] bg-[var(--surface-card)] border border-[var(--border-default)] px-2.5 py-1">
          {i18n.t('common.random')}
        </button>
        <button type="button" onclick={resetSelection} class="rounded-[8px] bg-[var(--surface-card)] border border-[var(--border-default)] px-2.5 py-1 text-[var(--text-secondary)]">
          {i18n.t('common.reset')}
        </button>
      </div>
    </div>

    <!-- Grid -->
    <div class="flex-1 overflow-y-auto pr-1 flex flex-col gap-2">
      {#if tab === 'icons'}
        {#if query.trim()}
          <div class="grid grid-cols-6 gap-2">
            {#each filteredIcons as ic (ic.name)}
              <button
                type="button"
                onclick={() => selectIcon(ic.name)}
                class="h-10 rounded-[10px] bg-[var(--surface-card)] border flex items-center justify-center {selectedIcon === ic.name
                  ? 'border-[var(--accent)] bg-[var(--accent-tint)]'
                  : 'border-[var(--border-default)]'}"
              >
                <AppIcon name={ic.name} size={18} color={selectedColor ?? '#F5F5F5'} />
              </button>
            {/each}
          </div>
        {:else}
          {#each CATEGORIES as cat}
            <div class="rounded-[10px] bg-[var(--bg-base)] border border-[var(--border-default)] p-2">
              <button
                type="button"
                onclick={() => (openCategory = openCategory === cat ? null : cat)}
                class="w-full flex items-center justify-between text-xs font-medium uppercase text-[var(--text-secondary)]"
              >
                <span>{cat}</span>
                <span>{openCategory === cat ? '⌄' : '>'}</span>
              </button>
              {#if openCategory === cat}
                <div class="grid grid-cols-6 gap-1.5 mt-2">
                  {#each ICON_CATALOG.filter((i) => i.category === cat) as ic (ic.name)}
                    <button
                      type="button"
                      onclick={() => selectIcon(ic.name)}
                      class="h-9 rounded-[8px] bg-[var(--surface-card)] border flex items-center justify-center {selectedIcon === ic.name
                        ? 'border-[var(--accent)] bg-[var(--accent-tint)]'
                        : 'border-[var(--border-default)]'}"
                    >
                      <AppIcon name={ic.name} size={17} color={selectedColor ?? '#F5F5F5'} />
                    </button>
                  {/each}
                </div>
              {/if}
            </div>
          {/each}
        {/if}
      {:else}
        <div class="grid grid-cols-6 gap-2">
          {#each filteredEmojis as em (em.emoji)}
            <button
              type="button"
              onclick={() => selectIcon(em.emoji)}
              class="h-10 rounded-[10px] bg-[var(--surface-card)] border text-lg flex items-center justify-center {selectedIcon === em.emoji
                ? 'border-[var(--accent)] bg-[var(--accent-tint)]'
                : 'border-[var(--border-default)]'}"
            >
              {em.emoji}
            </button>
          {/each}
        </div>
      {/if}
    </div>

    <div class="flex items-center justify-end gap-2 pt-2 border-t border-[var(--border-default)]">
      <button type="button" onclick={() => (appStore.activeModal = null)} class="rounded-[10px] bg-[var(--surface-card)] border border-[var(--border-default)] px-4 py-2 text-xs">
        {i18n.t('common.cancel')}
      </button>
      <button type="button" onclick={() => void saveAndClose()} class="rounded-[10px] bg-[var(--accent)] text-[var(--on-accent)] px-5 py-2 text-xs font-semibold">
        {i18n.t('common.done')}
      </button>
    </div>
  </div>
</div>
