<script lang="ts">
  interface Props {
    size?: number;
    color?: string;
    class?: string;
  }

  let {
    size = 14,
    color = 'currentColor',
    class: extraClass = '',
  }: Props = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  aria-hidden="true"
  class="inline-block shrink-0 {extraClass}"
>
  <path
    d="M 16.73 7.3 A 7.8 7.8 0 1 1 7.27 7.3"
    stroke={color}
    stroke-width="1.95"
    stroke-linecap="round"
    fill="none"
  />
  <path
    d="M 12 2.4 L 13.2 4.55 L 15.6 5.05 L 13.95 6.85 L 14.25 9.25 L 12 8.25 L 9.75 9.25 L 10.05 6.85 L 8.4 5.05 L 10.8 4.55 Z"
    fill={color}
    stroke={color}
    stroke-width="0.85"
    stroke-linejoin="round"
  />
</svg>
