<script lang="ts">
  import { untrack } from 'svelte';
  import type { EnergyKind, ObjectType } from '$lib/domain/types';
  import { appStore } from '$lib/application/appStore.svelte';
  import { workspaceStore } from '$lib/application/workspaceStore.svelte';
  import { i18n } from '$lib/i18n/index.svelte';
  import { getDefaultTypeColor } from '$lib/infrastructure/icons';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';
  import ProjectPickerDropdown from '$lib/presentation/common/ProjectPickerDropdown.svelte';

  interface Props {
    defaultType?: ObjectType;
    projectId?: string | null;
    parentObjectId?: string | null;
    onCreated?: () => void;
  }

  let {
    defaultType = 'task',
    projectId = null,
    parentObjectId = null,
    onCreated,
  }: Props = $props();

  const ALL_TYPES: ObjectType[] = [
    'task', 'note', 'habit', 'person', 'file', 'meeting',
    'voice_note', 'link', 'significant_date', 'book', 'secret',
  ];

  let objectType = $state<ObjectType>(untrack(() => defaultType));
  let title = $state('');
  let description = $state('');
  let priority = $state(0);
  let energyKind = $state<EnergyKind>('neutral');
  let durationMin = $state(30);
  let deadlineInput = $state('');
  let isAllDay = $state(false);
  let hasFixedTime = $state(false);
  let fixedStartTime = $state('10:00');
  let selectedProjectId = $state<string>(untrack(() => projectId ?? ''));
  let selectedTagIds = $state<string[]>([]);

  // Extra metadata fields for other object types
  let urlInput = $state('https://');
  let authorInput = $state('');
  let hostInput = $state('');
  let secretInput = $state('');

  function toggleTag(id: string) {
    selectedTagIds = selectedTagIds.includes(id)
      ? selectedTagIds.filter((x) => x !== id)
      : [...selectedTagIds, id];
  }

  async function submit() {
    if (!title.trim()) return;
    let deadlineTs: number | null = null;
    if (deadlineInput) {
      deadlineTs = Math.floor(new Date(deadlineInput).getTime() / 1000);
    }

    let scheduledStartTs: number | null = null;
    let scheduledEndTs: number | null = null;
    if (objectType === 'task' && hasFixedTime) {
      const [hh, mm] = fixedStartTime.split(':').map(Number);
      const now = new Date();
      const start = new Date(now.getFullYear(), now.getMonth(), now.getDate(), hh || 10, mm || 0, 0);
      scheduledStartTs = Math.floor(start.getTime() / 1000);
      scheduledEndTs = scheduledStartTs + durationMin * 60;
    }

    const metadata: Record<string, unknown> = {};
    if (objectType === 'link') metadata.url = urlInput;
    if (objectType === 'file') {
      const parts = title.trim().split('.');
      if (parts.length > 1) {
        metadata.ext = parts.pop()?.toLowerCase() ?? 'dat';
      }
      metadata.sizeLabel = '1.2 MB';
    }
    if (objectType === 'book') {
      metadata.author = authorInput;
      metadata.pagesRead = 0;
      metadata.pagesTotal = 250;
    }
    if (objectType === 'meeting') {
      metadata.platform = 'Google Meet';
      metadata.participants = ['You'];
    }

    await workspaceStore.createObject({
      type: objectType,
      title: title.trim(),
      description: description.trim(),
      priority,
      projectIds: selectedProjectId ? [selectedProjectId] : [],
      tagIds: selectedTagIds,
      metadata,
      deadlineTs,
      isAllDay: objectType === 'task' ? isAllDay : false,
      hasFixedTime: objectType === 'task' ? hasFixedTime : false,
      scheduledStartTs,
      scheduledEndTs,
      durationMin: objectType === 'task' ? durationMin : undefined,
      energyKind: objectType === 'task' ? energyKind : 'neutral',
      hostOrLogin: objectType === 'secret' ? hostInput : undefined,
      secretPayload: objectType === 'secret' ? secretInput : undefined,
      parentObjectId: parentObjectId ?? null,
    });
    appStore.activeModal = null;
    onCreated?.();
  }
</script>

<div class="fixed inset-0 z-[65] bg-black/75 flex items-center justify-center p-4">
  <div class="w-full max-w-lg rounded-[16px] bg-[var(--surface-popover)] border border-[var(--border-default)] p-5 flex flex-col gap-4 max-h-[90vh] overflow-y-auto">
    <div class="flex items-center justify-between">
      <h2 class="font-headline text-lg font-semibold">{i18n.t('common.create')}</h2>
      <button
        type="button"
        onclick={() => (appStore.activeModal = null)}
        class="text-sm text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
      >
        ✕
      </button>
    </div>

    <!-- 11 non-tx types selector (Transaction uses BudgetTxModal) -->
    <div class="flex flex-wrap gap-1.5">
      {#each ALL_TYPES as ot}
        {@const col = getDefaultTypeColor(ot)}
        <button
          type="button"
          onclick={() => (objectType = ot)}
          class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-xs font-medium border transition-colors {objectType === ot
            ? 'border-[var(--accent)] bg-[var(--accent-tint)] text-[var(--accent)]'
            : 'border-[var(--border-default)] bg-[var(--surface-card)] text-[var(--text-secondary)]'}"
        >
          <AppIcon fallbackType={ot} size={12} color={objectType === ot ? 'var(--accent)' : col} />
          <span>{i18n.t(`type.${ot}`)}</span>
        </button>
      {/each}
    </div>

    <div class="flex flex-col gap-3">
      <input
        type="text"
        bind:value={title}
        placeholder={i18n.t(`type.${objectType}`)}
        class="w-full rounded-[12px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3.5 py-2.5 text-sm text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent)]"
      />

      <textarea
        rows="2"
        bind:value={description}
        placeholder="..."
        class="w-full rounded-[12px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3.5 py-2 text-sm text-[var(--text-primary)] focus:outline-none focus:border-[var(--accent)]"
      ></textarea>

      <!-- Priority 0..3 -->
      <div class="flex items-center justify-between gap-2">
        <span class="text-xs text-[var(--text-secondary)]">{i18n.t('task.priority')}</span>
        <div class="flex gap-1.5">
          {#each [0, 1, 2, 3] as p}
            <button
              type="button"
              onclick={() => (priority = p)}
              class="rounded-[8px] px-2.5 py-1 text-xs border {priority === p
                ? 'border-[var(--accent)] bg-[var(--accent-tint)] text-[var(--accent)]'
                : 'border-[var(--border-default)] bg-[var(--surface-card)] text-[var(--text-secondary)]'}"
            >
              {i18n.t(`task.priority.${p}`)}
            </button>
          {/each}
        </div>
      </div>

      {#if objectType === 'task'}
        <div class="grid grid-cols-2 gap-2">
          <label class="flex flex-col gap-1 text-xs text-[var(--text-secondary)]">
            <span>{i18n.t('task.duration_min')}</span>
            <input
              type="number"
              min="5"
              step="5"
              bind:value={durationMin}
              class="rounded-[10px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3 py-1.5 text-sm text-[var(--text-primary)] font-mono-num"
            />
          </label>
          <label class="flex flex-col gap-1 text-xs text-[var(--text-secondary)]">
            <span>{i18n.t('task.deadline')}</span>
            <input
              type="datetime-local"
              bind:value={deadlineInput}
              class="rounded-[10px] bg-[var(--bg-base)] border border-[var(--border-default)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
            />
          </label>
        </div>

        <div class="flex flex-wrap items-center gap-1.5">
          {#each (['neutral', 'lotus', 'bolt_1', 'bolt_2', 'bolt_3'] as const) as ek}
            <button
              type="button"
              onclick={() => (energyKind = ek)}
              class="rounded-[8px] px-2.5 py-1 text-xs border {energyKind === ek
                ? 'border-[var(--accent)] bg-[var(--accent-tint)] text-[var(--accent)]'
                : 'border-[var(--border-default)] bg-[var(--surface-card)] text-[var(--text-secondary)]'}"
            >
              {i18n.t(`task.energy.${ek}`)}
            </button>
          {/each}
        </div>

        <div class="flex items-center gap-4 text-xs">
          <label class="flex items-center gap-1.5 cursor-pointer">
            <input type="checkbox" bind:checked={isAllDay} class="accent-[#FF7A00]" />
            <span>{i18n.t('task.all_day')}</span>
          </label>
          <label class="flex items-center gap-1.5 cursor-pointer">
            <input type="checkbox" bind:checked={hasFixedTime} class="accent-[#FF7A00]" />
            <span>{i18n.t('task.fixed_time')}</span>
          </label>
          {#if hasFixedTime}
            <input
              type="time"
              bind:value={fixedStartTime}
              class="rounded-[8px] bg-[var(--bg-base)] border border-[var(--border-default)] px-2 py-1 text-xs font-mono-num"
            />
          {/if}
        </div>
      {:else if objectType === 'link'}
        <input
          type="url"
          bind:value={urlInput}
          placeholder="https://..."
          class="rounded-[10px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3 py-2 text-sm font-mono-num"
        />
      {:else if objectType === 'book'}
        <input
          type="text"
          bind:value={authorInput}
          placeholder="Author"
          class="rounded-[10px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3 py-2 text-sm"
        />
      {:else if objectType === 'secret'}
        <input
          type="text"
          bind:value={hostInput}
          placeholder="user@host"
          class="rounded-[10px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3 py-2 text-sm font-mono-num"
        />
        <input
          type="password"
          bind:value={secretInput}
          placeholder="Secret value"
          class="rounded-[10px] bg-[var(--bg-base)] border border-[var(--border-default)] px-3 py-2 text-sm font-mono-num"
        />
      {/if}

      <!-- Project & Tags -->
      <div class="flex flex-col gap-1 text-xs text-[var(--text-secondary)]">
        <span>{i18n.t('common.projects')}</span>
        <ProjectPickerDropdown
          projects={workspaceStore.projects}
          selectedProjectId={selectedProjectId || null}
          onSelect={(pid) => (selectedProjectId = pid ?? '')}
          direction="up"
          triggerVariant="field"
        />
      </div>

      {#if workspaceStore.tags.length > 0}
        <div class="flex flex-wrap gap-1.5">
          {#each workspaceStore.tags as tag (tag.id)}
            <button
              type="button"
              onclick={() => toggleTag(tag.id)}
              class="rounded-full px-2.5 py-0.5 text-xs border {selectedTagIds.includes(tag.id)
                ? 'border-[var(--accent)] bg-[var(--accent-tint)] text-[var(--accent)]'
                : 'border-[var(--border-default)] bg-[var(--surface-card)] text-[var(--text-secondary)]'}"
            >
              #{tag.name}
            </button>
          {/each}
        </div>
      {/if}
    </div>

    <div class="flex items-center justify-end gap-2 pt-2 border-t border-[var(--border-default)]">
      <button
        type="button"
        onclick={() => (appStore.activeModal = null)}
        class="rounded-[10px] bg-[var(--surface-card)] border border-[var(--border-default)] px-4 py-2 text-xs font-medium"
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
