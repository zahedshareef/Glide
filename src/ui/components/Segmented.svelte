<script lang="ts" generics="T extends string | number">
  interface Option {
    value: T;
    label: string;
    hint?: string;
  }
  interface Props {
    label: string;
    value: T;
    options: Option[];
    onchange: (v: T) => void;
    inherited?: boolean;
    onreset?: () => void;
  }
  let { label, value, options, onchange, inherited = false, onreset }: Props = $props();
  const current = $derived(options.find((o) => o.value === value));
</script>

<div class="field" class:inherited>
  <div class="head">
    <span class="label">{label}</span>
    {#if onreset && !inherited}
      <button class="btn link" onclick={onreset}>Use global</button>
    {/if}
  </div>
  <div class="seg" role="radiogroup" aria-label={label}>
    {#each options as o (o.value)}
      <button role="radio" aria-checked={o.value === value} onclick={() => onchange(o.value)}>{o.label}</button>
    {/each}
  </div>
  {#if current?.hint}<p class="hint">{current.hint}</p>{/if}
</div>

<style>
  .field {
    padding: 8px 0;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    margin-bottom: 6px;
  }
  .label {
    font-weight: 500;
  }
  .head .btn {
    font-size: 12px;
  }
  .seg {
    display: flex;
    gap: 2px;
    padding: 3px;
    border-radius: var(--radius-sm);
    background: var(--panel-2);
    border: 1px solid var(--line);
  }
  .seg button {
    flex: 1;
    border: none;
    background: transparent;
    padding: 6px 10px;
    border-radius: 6px;
    cursor: pointer;
    font-weight: 500;
    color: var(--muted);
  }
  .seg button[aria-checked='true'] {
    background: var(--panel);
    color: var(--text);
    box-shadow: 0 1px 2px rgb(0 0 0 / 12%);
  }
  .inherited .seg button[aria-checked='true'] {
    color: var(--faint);
  }
  .hint {
    color: var(--muted);
    font-size: 13px;
    margin-top: 6px;
  }
</style>
