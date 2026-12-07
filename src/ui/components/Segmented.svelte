<script lang="ts" generics="T extends string | number">
  // A setting row with a small set of mutually exclusive choices on the right.
  interface Option {
    value: T;
    label: string;
    hint?: string;
  }
  interface Props {
    label: string;
    hint?: string;
    value: T;
    options: Option[];
    onchange: (v: T) => void;
    inherited?: boolean;
    onreset?: () => void;
  }
  let { label, hint, value, options, onchange, inherited = false, onreset }: Props = $props();
  const current = $derived(options.find((o) => o.value === value));
  const desc = $derived(current?.hint ?? hint);
</script>

<div class="setting" class:inherited>
  <div class="text">
    <span>{label}{#if inherited}<span class="desc"> · main</span>{/if}</span>
    {#if desc}<span class="desc">{desc}</span>{/if}
  </div>
  {#if onreset && !inherited}
    <button class="btn link" onclick={onreset} title="Use the value from your main settings">Use main</button>
  {/if}
  <div class="seg" role="radiogroup" aria-label={label}>
    {#each options as o (o.value)}
      <button role="radio" aria-checked={o.value === value} onclick={() => onchange(o.value)}>{o.label}</button>
    {/each}
  </div>
</div>

<style>
  .seg {
    display: flex;
    border: 1px solid var(--ctl-line);
    border-radius: 4px;
    overflow: hidden;
    flex: none;
  }
  .seg button {
    height: 30px;
    padding: 0 14px;
    border: none;
    background: var(--ctl);
    white-space: nowrap;
  }
  .seg button + button {
    border-left: 1px solid var(--ctl-line);
  }
  .seg button:hover {
    background: var(--ctl-hover);
  }
  .seg button[aria-checked='true'] {
    background: var(--accent);
    color: var(--on-accent);
  }
  .inherited .seg button[aria-checked='true'] {
    background: var(--faint);
    color: var(--card);
  }
</style>
