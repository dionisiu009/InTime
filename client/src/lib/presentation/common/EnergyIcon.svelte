<script lang="ts">
  import type { EnergyKind } from '$lib/domain/types';
  import { getEnergyMeta } from '$lib/domain/energyLevels';

  interface Props {
    kind: EnergyKind;
    active?: boolean;
    size?: number;
    class?: string;
  }

  let {
    kind,
    active = true,
    size = 18,
    class: extraClass = '',
  }: Props = $props();

  const meta = $derived(getEnergyMeta(kind));
  const fill = $derived(active ? meta.color : '#8E8E93');
</script>

<span
  class="inline-flex items-center justify-center shrink-0 transition-all duration-150 {active ? '' : 'opacity-50'} {extraClass}"
  style="color: {fill};"
>
  {#if kind === 'lotus'}
    <!-- 5-petal lotus -->
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <path
        d="M12 3.2C10.1 6.3 9.7 9.9 12 13.6C14.3 9.9 13.9 6.3 12 3.2Z"
        fill={fill}
      />
      <path
        d="M7.1 6.1C7.1 9.5 8.6 12.2 11.4 14.3C10.9 10.6 9.5 7.9 7.1 6.1Z"
        fill={fill}
        opacity="0.92"
      />
      <path
        d="M16.9 6.1C14.5 7.9 13.1 10.6 12.6 14.3C15.4 12.2 16.9 9.5 16.9 6.1Z"
        fill={fill}
        opacity="0.92"
      />
      <path
        d="M3.4 11.1C5.1 14.3 7.9 16.1 11.3 16.5C9.5 13.5 6.8 11.7 3.4 11.1Z"
        fill={fill}
        opacity="0.82"
      />
      <path
        d="M20.6 11.1C17.2 11.7 14.5 13.5 12.7 16.5C16.1 16.1 18.9 14.3 20.6 11.1Z"
        fill={fill}
        opacity="0.82"
      />
      <path
        d="M5.5 18.8C7.7 19.6 10.1 19.8 12 19.8C13.9 19.8 16.3 19.6 18.5 18.8C16.6 17.6 14.4 17.1 12 17.1C9.6 17.1 7.4 17.6 5.5 18.8Z"
        fill={fill}
        opacity="0.9"
      />
    </svg>
  {:else if kind === 'neutral'}
    <!-- Circle with dot inside -->
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <circle cx="12" cy="12" r="8.2" stroke={fill} stroke-width="2" />
      <circle cx="12" cy="12" r="2.6" fill={fill} />
    </svg>
  {:else if kind === 'bolt_1'}
    <!-- 1 lightning bolt -->
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <path
        d="M13.5 2.5L5.5 13.2H11.4L10.3 21.5L18.5 10.8H12.6L13.5 2.5Z"
        fill={fill}
      />
    </svg>
  {:else if kind === 'bolt_2'}
    <!-- 2 lightning bolts -->
    <svg width={Math.round(size * 1.45)} height={size} viewBox="0 0 34 24" fill="none" aria-hidden="true">
      <path d="M10.8 3L4.2 13.1H9.1L8.1 21L14.9 10.9H10L10.8 3Z" fill={fill} />
      <path d="M24.8 3L18.2 13.1H23.1L22.1 21L28.9 10.9H24L24.8 3Z" fill={fill} />
    </svg>
  {:else}
    <!-- 3 lightning bolts -->
    <svg width={Math.round(size * 1.85)} height={size} viewBox="0 0 44 24" fill="none" aria-hidden="true">
      <path d="M9.6 3.2L3.5 13.1H8L7 20.8L13.3 10.9H8.8L9.6 3.2Z" fill={fill} />
      <path d="M22.6 3.2L16.5 13.1H21L20 20.8L26.3 10.9H21.8L22.6 3.2Z" fill={fill} />
      <path d="M35.6 3.2L29.5 13.1H34L33 20.8L39.3 10.9H34.8L35.6 3.2Z" fill={fill} />
    </svg>
  {/if}
</span>
