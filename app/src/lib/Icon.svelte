<script lang="ts">
  import type { Icon } from "./drag/dropzone";

  let { name, size = 40 }: { name: Icon; size?: number } = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="2"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
  class:spin={name === "spinner"}
>
  {#if name === "download"}
    <path d="M12 3v12" /><path d="m7 10 5 5 5-5" /><path d="M5 21h14" />
  {:else if name === "link"}
    <path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71" />
    <path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71" />
  {:else if name === "question"}
    <circle cx="12" cy="12" r="9" /><path
      d="M9.5 9a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .9-1 1.6V14"
    />
    <path d="M12 17h.01" />
  {:else if name === "block"}
    <circle cx="12" cy="12" r="9" /><path d="m5.6 5.6 12.8 12.8" />
  {:else if name === "check"}
    <circle cx="12" cy="12" r="9" /><path d="m8 12 3 3 5-6" />
  {:else if name === "alert"}
    <circle cx="12" cy="12" r="9" /><path d="M12 7v6" /><path d="M12 17h.01" />
  {:else if name === "spinner"}
    <path d="M21 12a9 9 0 1 1-6.2-8.56" />
  {/if}
</svg>

<style>
  .spin {
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .spin {
      animation: none;
    }
  }
</style>
