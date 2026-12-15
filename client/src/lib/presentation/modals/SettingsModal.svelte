<script lang="ts">
  import { onMount } from 'svelte';
  import { appStore } from '$lib/application/appStore.svelte';
  import { budgetStore } from '$lib/application/budgetStore.svelte';
  import { schedulerStore } from '$lib/application/schedulerStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { i18n, type Locale } from '$lib/i18n/index.svelte';
  import {
    fetchServerEmbeddingStatus,
    GEMINI_EMBEDDING_2_MODEL,
    triggerServerEmbeddingsNow,
    type ServerEmbeddingStatus,
  } from '$lib/infrastructure/embeddings';
  import { ACCENT_SWATCHES, UI_ICONS } from '$lib/infrastructure/icons';

  let nickname = $state(appStore.settings.profileNickname);
  let spaceName = $state(appStore.settings.spaceName);
  let currency = $state(appStore.settings.currency);
  let energyBudget = $state(appStore.settings.dailyEnergyBudget);
  let accentColor = $state(appStore.settings.accentColor);
  let syncServerUrl = $state(appStore.settings.syncServerUrl ?? 'http://127.0.0.1:8787');
  let embeddingModel = GEMINI_EMBEDDING_2_MODEL;
  let embeddingKeys = $state<string[]>([...(appStore.settings.embeddingApiKeys ?? [])]);
  let newApiKey = $state('');
  let revealedKeys = $state<Set<number>>(new Set());
  let reindexing = $state(false);
  let serverStatus = $state<ServerEmbeddingStatus | null>(null);

  async function refreshServerStatus() {
    serverStatus = await fetchServerEmbeddingStatus(
      syncServerUrl,
      appStore.settings.spaceId || 'default',
    );
  }

  onMount(() => {
    void refreshServerStatus();
  });

  function addEmbeddingKey() {
    const trimmed = newApiKey.trim();
    if (!trimmed) return;
    if (!embeddingKeys.includes(trimmed)) {
      embeddingKeys = [...embeddingKeys, trimmed];
    }
    newApiKey = '';
  }

  function removeEmbeddingKey(idx: number) {
    embeddingKeys = embeddingKeys.filter((_, i) => i !== idx);
  }

  function toggleRevealKey(idx: number) {
    const next = new Set(revealedKeys);
    if (next.has(idx)) next.delete(idx);
    else next.add(idx);
    revealedKeys = next;
  }

  function maskKey(k: string): string {
    if (k.length <= 12) return '••••••••';
    return `${k.slice(0, 6)}••••••${k.slice(-4)}`;
  }

  async function runReindex() {
    if (reindexing) return;
    reindexing = true;
    try {
      await appStore.saveSettings({
        embeddingApiKeys: embeddingKeys,
        embeddingModel,
        syncServerUrl,
      });
      const res = await triggerServerEmbeddingsNow(
        syncServerUrl,
        appStore.settings.spaceId || 'default',
        workspaceStore.allObjects,
        embeddingKeys,
      );
      await refreshServerStatus();
      if (!res.online) {
        appStore.showToast(i18n.t('settings.embeddings_offline'));
      } else {
        appStore.showToast(
          i18n.t('settings.embeddings_synced', {
            count: res.processed > 0 ? res.processed : res.pulled,
          }),
        );
      }
    } finally {
      reindexing = false;
    }
  }

  const LOCALES: { code: Locale; label: string }[] = [
    { code: 'uk', label: 'Українська' },
    { code: 'en', label: 'English' },
    { code: 'ru', label: 'Русский' },
  ];

  async function switchLocale(loc: Locale) {
    await appStore.saveSettings({ locale: loc });
  }

  async function saveAll() {
    await appStore.saveSettings({
      profileNickname: nickname,
      spaceName,
      currency,
      dailyEnergyBudget: Math.min(60, Math.max(1, Number(energyBudget) || 12)),
      accentColor,
      embeddingModel,
      embeddingApiKeys: embeddingKeys,
      syncServerUrl,
    });
    await budgetStore.load();
    appStore.activeModal = null;
  }

  async function resetDemo() {
    await workspaceStore.resetDemo();
    await Promise.all([budgetStore.load(), schedulerStore.load()]);
    appStore.activeModal = null;
  }
</script>

<div class="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4">
  <div class="w-full max-w-md rounded-[16px] bg-[var(--surface-popover)] border border-[var(--border-default)] p-5 flex flex-col gap-4 max-h-[90vh] overflow-y-auto">
    <div class="flex items-center justify-between">
      <h2 class="font-headline text-lg font-semibold">{i18n.t('settings.title')}</h2>
      <button type="button" onclick={() => (appStore.activeModal = null)} class="text-sm text-[var(--text-secondary)]">✕</button>
    </div>

    <!-- Language (local only, lazy Vite chunks) -->
    <div class="flex flex-col gap-1.5">
      <span class="text-xs text-[var(--text-secondary)]">{i18n.t('settings.language')}</span>
      <div class="grid grid-cols-3 gap-1.5">
        {#each LOCALES as loc}
          <button
            type="button"
            onclick={() => switchLocale(loc.code)}
            class="rounded-[10px] py-2 text-xs font-medium border transition-colors {i18n.locale === loc.code
              ? 'border-[var(--accent)] bg-[var(--accent-tint)] text-[var(--accent)]'
              : 'border-[var(--border-default)] bg-[var(--surface-card)] text-[var(--text-primary)]'}"
          >
            {loc.label}
          </button>
        {/each}
      </div>
    </div>

    <!-- Accent Color -->
    <div class="flex flex-col gap-1.5">
      <span class="text-xs text-[var(--text-secondary)]">{i18n.t('settings.accent_color')}</span>
      <div class="flex items-center gap-2">
        {#each ACCENT_SWATCHES as sw}
          <button
            type="button"
            onclick={() => {
              accentColor = sw;
              appStore.applyAccentColor(sw);
            }}
            aria-label={sw}
            class="h-7 w-7 rounded-full transition-transform {accentColor === sw ? 'scale-115 ring-2 ring-white' : ''}"
            style="background-color: {sw};"
          ></button>
        {/each}
      </div>
    </div>

    <div class="grid grid-cols-2 gap-3">
      <label class="flex flex-col gap-1 text-xs text-[var(--text-secondary)]">
        <span>{i18n.t('settings.nickname')}</span>
        <input
          type="text"
          bind:value={nickname}
          class="rounded-[10px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3 py-2 text-sm text-[var(--text-primary)]"
        />
      </label>
      <label class="flex flex-col gap-1 text-xs text-[var(--text-secondary)]">
        <span>{i18n.t('settings.currency')}</span>
        <select
          bind:value={currency}
          class="rounded-[10px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3 py-2 text-sm text-[var(--text-primary)]"
        >
          <option value="UAH">UAH (₴)</option>
          <option value="USD">USD ($)</option>
          <option value="EUR">EUR (€)</option>
        </select>
      </label>
    </div>

    <div class="grid grid-cols-2 gap-3">
      <label class="flex flex-col gap-1 text-xs text-[var(--text-secondary)]">
        <span>{i18n.t('nav.space')}</span>
        <input
          type="text"
          bind:value={spaceName}
          class="rounded-[10px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3 py-2 text-sm text-[var(--text-primary)]"
        />
      </label>
      <label class="flex flex-col gap-1 text-xs text-[var(--text-secondary)]">
        <span>{i18n.t('settings.energy_budget')}</span>
        <input
          type="number"
          min="1"
          max="60"
          bind:value={energyBudget}
          class="rounded-[10px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3 py-2 text-sm font-mono-num text-[var(--text-primary)]"
        />
      </label>
    </div>

    {#if appStore.settings.spacePath}
      <div class="rounded-[10px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3 py-2 text-[11px] font-mono-num text-[var(--text-secondary)] break-all">
        <span class="block text-[10px] uppercase mb-0.5">{i18n.t('settings.space_path')}</span>
        {appStore.settings.spacePath}
      </div>
    {/if}

    <div class="rounded-[12px] bg-[var(--surface-card)] border border-[var(--border-default)] p-3 flex flex-col gap-2.5">
      <div class="flex items-center justify-between gap-2">
        <span class="text-xs font-medium text-[var(--text-primary)]">
          {i18n.t('settings.ai_embeddings')}
        </span>
        <button
          type="button"
          disabled={reindexing}
          onclick={runReindex}
          class="rounded-[8px] bg-[var(--accent-tint)] text-[var(--accent)] px-2.5 py-1 text-[11px] font-medium disabled:opacity-40"
        >
          {reindexing ? i18n.t('settings.reindexing') : i18n.t('settings.reindex_now')}
        </button>
      </div>

      <label class="flex flex-col gap-1 text-[11px] text-[var(--text-secondary)]">
        <span>{i18n.t('settings.sync_server_url')}</span>
        <div class="flex items-center gap-1.5">
          <input
            type="text"
            bind:value={syncServerUrl}
            onblur={() => void refreshServerStatus()}
            placeholder="http://127.0.0.1:8787"
            class="flex-1 min-w-0 rounded-[9px] bg-[var(--bg-base)] border border-[var(--border-default)] px-2.5 py-1.5 text-xs font-mono-num text-[var(--text-primary)]"
          />
          <button
            type="button"
            onclick={() => void refreshServerStatus()}
            class="rounded-[9px] bg-[var(--bg-base)] border border-[var(--border-default)] hover:border-[var(--accent)] p-1.5 text-[var(--text-secondary)]"
            aria-label="Refresh server status"
          >
            <UI_ICONS.RefreshCw size={13} />
          </button>
        </div>
      </label>

      {#if serverStatus}
        <div class="flex flex-wrap items-center gap-2 rounded-[9px] bg-[var(--bg-base)] border border-[var(--border-default)] px-2.5 py-1.5 text-[11px] font-mono-num">
          <span
            class="inline-flex items-center gap-1 font-medium {serverStatus.online
              ? 'text-[#6BD968]'
              : 'text-[#8E8E93]'}"
          >
            <span
              class="h-2 w-2 rounded-full {serverStatus.online ? 'bg-[#6BD968]' : 'bg-[#6E6E73]'}"
            ></span>
            {serverStatus.online
              ? i18n.t('settings.server_online')
              : i18n.t('settings.server_offline')}
          </span>
          {#if serverStatus.online}
            <span class="text-[var(--text-secondary)]">
              {i18n.t('settings.server_queue_status', {
                embedded: serverStatus.embeddedCount,
                total: serverStatus.totalObjects,
                pending: serverStatus.pendingCount,
                healthy: serverStatus.healthyKeyCount,
                keys: serverStatus.keyCount,
              })}
            </span>
          {/if}
        </div>
      {/if}

      <div class="flex flex-col gap-1 text-[11px] text-[var(--text-secondary)]">
        <span>{i18n.t('settings.embedding_model')}</span>
        <div class="rounded-[9px] bg-[var(--bg-base)] border border-[var(--border-default)] px-2.5 py-1.5 text-xs font-mono-num text-[var(--text-primary)]">
          gemini-embedding-2-preview (768-dim · 1h server debounce)
        </div>
      </div>

      <div class="flex flex-col gap-1.5">
        <span class="text-[11px] text-[var(--text-secondary)]">{i18n.t('settings.api_keys')}</span>
        {#each embeddingKeys as key, idx (key + idx)}
          <div class="flex items-center gap-1.5 rounded-[9px] bg-[var(--bg-base)] border border-[var(--border-default)] px-2.5 py-1.5 text-[11.5px] font-mono-num">
            <span class="text-[10px] text-[var(--accent)] shrink-0">#{idx + 1}</span>
            <span class="flex-1 truncate text-[var(--text-primary)]">
              {revealedKeys.has(idx) ? key : maskKey(key)}
            </span>
            <button
              type="button"
              onclick={() => toggleRevealKey(idx)}
              class="text-[var(--text-secondary)] hover:text-[var(--text-primary)] p-0.5"
              aria-label="Toggle reveal"
            >
              {#if revealedKeys.has(idx)}
                <UI_ICONS.EyeOff size={13} />
              {:else}
                <UI_ICONS.Eye size={13} />
              {/if}
            </button>
            <button
              type="button"
              onclick={() => removeEmbeddingKey(idx)}
              class="text-[var(--text-secondary)] hover:text-[var(--status-error)] p-0.5"
              aria-label={i18n.t('common.delete')}
            >
              <UI_ICONS.X size={13} />
            </button>
          </div>
        {/each}

        <div class="flex items-center gap-1.5">
          <input
            type="text"
            bind:value={newApiKey}
            placeholder={i18n.t('settings.key_placeholder')}
            class="flex-1 min-w-0 rounded-[9px] bg-[var(--bg-base)] border border-[var(--border-default)] px-2.5 py-1.5 text-xs font-mono-num text-[var(--text-primary)]"
          />
          <button
            type="button"
            onclick={addEmbeddingKey}
            class="rounded-[9px] bg-[var(--surface-popover)] border border-[var(--border-default)] hover:border-[var(--accent)] px-2.5 py-1.5 text-[11px] text-[var(--text-primary)] shrink-0"
          >
            {i18n.t('settings.add_key')}
          </button>
        </div>
        <p class="text-[10.5px] text-[var(--text-secondary)]">
          {i18n.t('settings.api_keys_hint')}
        </p>
      </div>
    </div>

    <div class="rounded-[12px] bg-[var(--surface-card)] border border-[var(--border-default)] p-3 flex items-center justify-between gap-2">
      <span class="text-xs text-[var(--text-secondary)]">{i18n.t('settings.demo_data')}</span>
      <button
        type="button"
        onclick={resetDemo}
        class="rounded-[8px] bg-[var(--accent-tint)] text-[var(--accent)] px-3 py-1.5 text-xs font-medium"
      >
        {i18n.t('settings.reset_demo')}
      </button>
    </div>

    <div class="flex items-center justify-end gap-2 pt-2 border-t border-[var(--border-default)]">
      <button
        type="button"
        onclick={() => (appStore.activeModal = null)}
        class="rounded-[10px] bg-[var(--surface-card)] border border-[var(--border-default)] px-4 py-2 text-xs"
      >
        {i18n.t('common.cancel')}
      </button>
      <button
        type="button"
        onclick={saveAll}
        class="rounded-[10px] bg-[var(--accent)] text-[var(--on-accent)] px-5 py-2 text-xs font-semibold"
      >
        {i18n.t('common.save')}
      </button>
    </div>
  </div>
</div>
