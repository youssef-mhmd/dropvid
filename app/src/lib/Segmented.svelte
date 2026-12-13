<!--
  Segmented control over real radio buttons. Segments share the width equally
  and their content is centred; the selected segment is marked by a tangerine
  thumb that slides between them (cross-fade only with reduced motion).
-->
<script lang="ts" generics="T extends string">
  import Icon from "./Icon.svelte";
  import type { Icon as IconName } from "./drag/dropzone";

  let {
    value,
    options,
    label,
    name,
    onchange,
  }: {
    value: T;
    options: { value: T; label: string; icon?: IconName }[];
    /** Accessible name of the group. */
    label: string;
    /** Radio group name; unique on the page. */
    name: string;
    onchange: (value: T) => void;
  } = $props();

  const index = $derived(
    Math.max(
      0,
      options.findIndex((o) => o.value === value),
    ),
  );
</script>

<div
  class="seg"
  role="radiogroup"
  aria-label={label}
  style:--n={options.length}
  style:--i={index}
>
  <span class="thumb" aria-hidden="true"></span>
  {#each options as o (o.value)}
    <label class:on={o.value === value}>
      <input
        type="radio"
        {name}
        value={o.value}
        checked={o.value === value}
        onchange={() => onchange(o.value)}
      />
      {#if o.icon}<Icon name={o.icon} size={15} />{/if}
      <span>{o.label}</span>
    </label>
  {/each}
</div>

<style>
  .seg {
    position: relative;
    display: inline-grid;
    grid-template-columns: repeat(var(--n), minmax(0, 1fr));
    padding: 3px;
    border-radius: 10px;
    background: var(--surface-2);
    box-shadow: inset 0 0 0 1px var(--border);
  }
  .thumb {
    position: absolute;
    top: 3px;
    bottom: 3px;
    left: 3px;
    width: calc((100% - 6px) / var(--n));
    border-radius: 7px;
    background: var(--accent);
    box-shadow: var(--shadow-sm);
    transform: translateX(calc(var(--i) * 100%));
    transition: transform 260ms var(--ease-out);
  }
  label {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-width: 72px;
    height: 30px;
    padding: 0 14px;
    box-sizing: border-box;
    border-radius: 7px;
    color: var(--text-2);
    font-size: 0.8125rem;
    font-weight: 500;
    line-height: 1;
    white-space: nowrap;
    transition: color 200ms var(--ease-out);
  }
  label:hover {
    color: var(--text-1);
  }
  label.on {
    color: var(--on-accent);
    font-weight: 600;
  }
  input {
    position: absolute;
    inset: 0;
    margin: 0;
    opacity: 0;
  }
  label:has(input:focus-visible) {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
  }

  @media (prefers-reduced-motion: reduce) {
    .thumb {
      transition: none;
    }
  }
</style>
