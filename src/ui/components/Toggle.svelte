<script lang="ts">
  interface Props {
    label: string;
    hint?: string;
    checked: boolean;
    onchange: (v: boolean) => void;
    disabled?: boolean;
  }
  let { label, hint, checked, onchange, disabled = false }: Props = $props();
  const id = `t-${Math.random().toString(36).slice(2, 9)}`;
</script>

<div class="row" class:disabled>
  <label for={id}>
    <span class="label">{label}</span>
    {#if hint}<span class="hint">{hint}</span>{/if}
  </label>
  <button
    {id}
    class="switch"
    role="switch"
    aria-label={label}
    aria-checked={checked}
    {disabled}
    onclick={() => onchange(!checked)}
  >
    <span></span>
  </button>
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 10px 0;
  }
  .row + :global(.row) {
    border-top: 1px solid var(--line);
  }
  .disabled {
    opacity: 0.55;
  }
  label {
    display: flex;
    flex-direction: column;
    cursor: pointer;
  }
  .label {
    font-weight: 500;
  }
  .hint {
    color: var(--muted);
    font-size: 13px;
  }
  .switch {
    flex: none;
    width: 40px;
    height: 22px;
    border-radius: 999px;
    border: 1px solid var(--line);
    background: var(--panel-2);
    padding: 2px;
    cursor: pointer;
  }
  .switch span {
    display: block;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--faint);
  }
  .switch[aria-checked='true'] {
    background: var(--accent);
    border-color: var(--accent);
  }
  .switch[aria-checked='true'] span {
    background: var(--accent-text);
    transform: translateX(18px);
  }
</style>
