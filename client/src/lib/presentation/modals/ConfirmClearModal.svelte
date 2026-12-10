<script lang="ts">
  import { i18n } from '$lib/i18n/index.svelte';
  import { UI_ICONS } from '$lib/infrastructure/icons';

  interface Props {
    title?: string;
    message?: string;
    onConfirm: () => void;
    onCancel: () => void;
  }

  let {
    title = i18n.t('clear_confirm.title'),
    message = i18n.t('clear_confirm.message'),
    onConfirm,
    onCancel,
  }: Props = $props();
</script>

<!-- Clicking outside backdrop acts strictly as Cancel -->
<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="fixed inset-0 z-[90] bg-black/75 flex items-center justify-center p-4" onclick={onCancel}>
  <div
    class="w-full max-w-[310px] rounded-[20px] bg-[#161616] border border-[var(--border-default)] p-5 animate-modal-pop shadow-2xl"
    onclick={(e) => e.stopPropagation()}
  >
    <div class="flex items-center gap-2.5 mb-2">
      <UI_ICONS.Trash2 size={19} class="text-[#EF4444] shrink-0" />
      <h3 class="font-headline text-[17px] font-semibold text-[var(--text-primary)]">
        {title}
      </h3>
    </div>
    <p class="text-[13.5px] text-[var(--text-secondary)] mb-5 leading-relaxed">
      {message}
    </p>
    <div class="flex items-center justify-between pt-1">
      <button
        type="button"
        onclick={onCancel}
        class="text-[14px] font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)] py-1 px-1 transition-colors"
      >
        {i18n.t('common.cancel')}
      </button>
      <button
        type="button"
        onclick={onConfirm}
        class="text-[14px] font-semibold text-[var(--accent)] hover:brightness-110 py-1 px-1 transition-colors"
      >
        {i18n.t('common.confirm')}
      </button>
    </div>
  </div>
</div>
