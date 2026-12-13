<!--
  Phosphor icons (MIT, @phosphor-icons/core), inlined at build time.
-->
<script lang="ts">
  import type { Icon } from "./drag/dropzone";
  import download from "@phosphor-icons/core/bold/download-simple-bold.svg?raw";
  import link from "@phosphor-icons/core/bold/link-simple-horizontal-bold.svg?raw";
  import question from "@phosphor-icons/core/fill/question-fill.svg?raw";
  import block from "@phosphor-icons/core/bold/prohibit-bold.svg?raw";
  import check from "@phosphor-icons/core/fill/check-circle-fill.svg?raw";
  import alert from "@phosphor-icons/core/fill/warning-circle-fill.svg?raw";
  import spinner from "@phosphor-icons/core/bold/circle-notch-bold.svg?raw";
  import x from "@phosphor-icons/core/bold/x-bold.svg?raw";
  import folder from "@phosphor-icons/core/bold/folder-open-bold.svg?raw";
  import play from "@phosphor-icons/core/bold/play-bold.svg?raw";
  import retry from "@phosphor-icons/core/bold/arrow-clockwise-bold.svg?raw";
  import film from "@phosphor-icons/core/bold/film-strip-bold.svg?raw";
  import gear from "@phosphor-icons/core/bold/gear-six-bold.svg?raw";

  const svgs: Record<Icon, string> = {
    download,
    link,
    question,
    block,
    check,
    alert,
    spinner,
    x,
    folder,
    play,
    retry,
    film,
    gear,
  };

  let { name, size = 23 }: { name: Icon; size?: number } = $props();
</script>

<!-- Trusted, bundled SVG files: safe to inline. -->
<span
  class="icon"
  class:spin={name === "spinner"}
  style:--size="{size}px"
  aria-hidden="true"
>
  {@html svgs[name]}
</span>

<style>
  .icon {
    display: inline-flex;
    width: var(--size);
    height: var(--size);
  }
  .icon :global(svg) {
    width: 100%;
    height: 100%;
  }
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
