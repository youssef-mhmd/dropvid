<!--
  The DropVid symbol: a D whose counter is a play button turned down. This is
  the small-size cut from brand/logo/dropvid-symbol-small.svg (built by
  brand/build_logo.py); keep the two in step. Colour comes from `color`
  (default: the brand tangerine token).
-->
<script lang="ts">
  let { size = 20, color = "var(--brand)" }: { size?: number; color?: string } =
    $props();
</script>

<svg
  class="mark"
  viewBox="35 34 188 188"
  width={size}
  height={size}
  aria-hidden="true"
  style:color
>
  <path
    fill="currentColor"
    fill-rule="evenodd"
    d="M 70 40 H 124 A 88 88 0 0 1 124 216 H 70 A 24 24 0 0 1 46 192 V 64 A 24 24 0 0 1 70 40 Z M 74 80.93 Q 70 74 78 74 L 166 74 Q 174 74 170 80.93 L 126 157.14 Q 122 164.07 118 157.14 Z"
  />
</svg>

<style>
  .mark {
    display: block;
    flex: none;
  }
</style>
