<script lang="ts">
  // A Windows ToggleSwitch in a setting row: label and description on the left,
  // "On"/"Off" and the switch on the right.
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

<div class="setting" class:disabled>
  <label class="text" for={id}>
    <span>{label}</span>
    {#if hint}<span class="desc">{hint}</span>{/if}
  </label>
  <span class="state" aria-hidden="true">{checked ? 'On' : 'Off'}</span>
  <button {id} class="switch" role="switch" aria-label={label} aria-checked={checked} {disabled} onclick={() => onchange(!checked)}>
    <span></span>
  </button>
</div>

<style>
  .disabled {
    opacity: 0.5;
  }
  .state {
    min-width: 22px;
    text-align: right;
  }
  label {
    cursor: default;
  }
  .switch {
    flex: none;
    position: relative;
    width: 40px;
    height: 20px;
    border-radius: 10px;
    border: 1px solid var(--switch-off);
    background: transparent;
    padding: 0;
  }
  .switch span {
    position: absolute;
    top: 50%;
    left: 4px;
    width: 12px;
    height: 12px;
    margin-top: -6px;
    border-radius: 50%;
    background: var(--switch-off);
  }
  .switch:hover span {
    width: 14px;
    height: 14px;
    margin-top: -7px;
  }
  .switch[aria-checked='true'] {
    background: var(--accent);
    border-color: var(--accent);
  }
  .switch[aria-checked='true'] span {
    background: var(--on-accent);
    transform: translateX(19px);
  }
  .switch[aria-checked='true']:hover span {
    transform: translateX(17px);
  }
</style>
