<!--
  Kubai line icons (MIT, see ./icons/LICENSE): 24-grid rounded strokes,
  exported at stroke 2 with currentColor, inlined at build time.
-->
<script lang="ts">
  import type { Icon } from "./drag/dropzone";
  import download from "./icons/download.svg?raw";
  import link from "./icons/link.svg?raw";
  import question from "./icons/circle-help.svg?raw";
  import block from "./icons/ban.svg?raw";
  import spinner from "./icons/loader-circle.svg?raw";
  import check from "./icons/circle-check.svg?raw";
  import alert from "./icons/circle-alert.svg?raw";
  import x from "./icons/x.svg?raw";
  import folder from "./icons/folder-open.svg?raw";
  import play from "./icons/play.svg?raw";
  import retry from "./icons/rotate-cw.svg?raw";
  import film from "./icons/film.svg?raw";
  import gear from "./icons/settings.svg?raw";
  import minus from "./icons/minus.svg?raw";
  import chevronDown from "./icons/chevron-down.svg?raw";
  import back from "./icons/chevron-left.svg?raw";
  import clear from "./icons/list-x.svg?raw";
  import paste from "./icons/clipboard-paste.svg?raw";
  import logs from "./icons/logs.svg?raw";
  import sun from "./icons/sun.svg?raw";
  import moon from "./icons/moon.svg?raw";
  import monitor from "./icons/monitor.svg?raw";
  import all from "./icons/list-video.svg?raw";
  import active from "./icons/circle-arrow-down.svg?raw";
  import clock from "./icons/clock.svg?raw";
  import checkmark from "./icons/check.svg?raw";
  import playlist from "./icons/library.svg?raw";
  import channel from "./icons/user-round.svg?raw";
  import selectAll from "./icons/list-checks.svg?raw";
  import eye from "./icons/eye.svg?raw";
  import eyeOff from "./icons/eye-off.svg?raw";
  import music from "./icons/music.svg?raw";
  import pointer from "./icons/mouse-pointer-click.svg?raw";
  import update from "./icons/circle-arrow-up.svg?raw";
  import palette from "./icons/palette.svg?raw";
  import wrench from "./icons/wrench.svg?raw";
  import zap from "./icons/zap.svg?raw";
  import layers from "./icons/layers.svg?raw";
  import info from "./icons/info.svg?raw";

  const svgs: Record<Icon, string> = {
    download,
    link,
    question,
    block,
    spinner,
    check,
    alert,
    x,
    folder,
    play,
    retry,
    film,
    gear,
    minus,
    "chevron-down": chevronDown,
    back,
    clear,
    paste,
    logs,
    sun,
    moon,
    monitor,
    all,
    active,
    clock,
    checkmark,
    playlist,
    channel,
    "select-all": selectAll,
    eye,
    "eye-off": eyeOff,
    music,
    pointer,
    update,
    palette,
    wrench,
    zap,
    layers,
    info,
  };

  let { name, size = 20 }: { name: Icon; size?: number } = $props();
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
    flex: none;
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
