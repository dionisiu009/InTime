<script lang="ts">
  import type { ObjectType } from '$lib/domain/types';
  import {
    getDefaultTypeIcon,
    isEmojiIcon,
    resolveIconComponent,
  } from '$lib/infrastructure/icons';

  interface Props {
    name?: string | null;
    fallbackType?: ObjectType;
    size?: number;
    color?: string | null;
    class?: string;
  }

  let { name = null, fallbackType, size = 16, color = null, class: className = '' }: Props = $props();

  const isEmoji = $derived(isEmojiIcon(name));
  const IconComp = $derived(
    name && !isEmoji
      ? resolveIconComponent(name)
      : fallbackType
        ? getDefaultTypeIcon(fallbackType)
        : resolveIconComponent(null),
  );
</script>

{#if isEmoji && name}
  <span
    class="inline-flex items-center justify-center leading-none select-none {className}"
    style="font-size: {size}px;"
  >
    {name}
  </span>
{:else}
  <IconComp
    {size}
    class={className}
    style={color ? `color: ${color};` : undefined}
  />
{/if}
