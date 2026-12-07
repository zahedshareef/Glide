<script lang="ts">
  import Icon from './Icon.svelte';
  import ProfileEditor from './ProfileEditor.svelte';
  import Segmented from './Segmented.svelte';
  import Toggle from './Toggle.svelte';
  import { api } from '../lib/ipc';
  import { store } from '../lib/state.svelte';
  import type { AppInfo, Params } from '../lib/types';

  const s = $derived(store.settings!);
  const names = $derived(Object.keys(s.apps).sort());
  let open = $state<string | null>(null);
  let running = $state<AppInfo[]>([]);
  let typed = $state('');
  let picking = $state(false);

  const normalize = (n: string) => n.trim().split(/[\\/]/).pop()!.toLowerCase().replace(/\.exe$/, '');

  // "Customize…" in the tray flyout lands here with that app's rule open.
  $effect(() => {
    const app = store.focusApp;
    if (!app) return;
    store.focusApp = null;
    add(app);
    requestAnimationFrame(() => document.getElementById(`app-${app}`)?.scrollIntoView({ block: 'center' }));
  });

  async function refresh() {
    picking = true;
    running = await api.runningApps();
  }

  function add(name: string) {
    const key = normalize(name);
    if (!key) return;
    if (!s.apps[key]) store.update((x) => (x.apps[key] = { smooth: true, profile: {} }));
    open = key;
    typed = '';
    picking = false;
  }

  function remove(name: string) {
    store.update((x) => delete x.apps[name]);
    if (open === name) open = null;
  }

  function effective(name: string): Params {
    return { ...s.profile, ...s.apps[name].profile } as Params;
  }

  const customized = (name: string) => Object.keys(s.apps[name].profile).length;
</script>

<h1 class="page-title">Per-app rules</h1>

<div class="stack">
  <Segmented
    label="Smooth scrolling in"
    value={s.only_listed ? 'listed' : 'all'}
    options={[
      { value: 'all', label: 'Every app', hint: 'Every app except the ones you switch off below. Recommended.' },
      { value: 'listed', label: 'Only apps I list', hint: 'Only the apps below that are switched on.' },
    ]}
    onchange={(v) => store.update((x) => (x.only_listed = v === 'listed'))}
  />
</div>

<h2 class="group-title">Apps</h2>
<div class="stack">
  <div class="setting">
    <div class="text">
      <span>Add an app</span>
      <span class="desc">Switch Glide off for a game, or give an app its own feel. Anything you don't change uses your main settings.</span>
    </div>
    <div class="add">
      <input
        class="field"
        placeholder="e.g. chrome or excel.exe"
        bind:value={typed}
        onkeydown={(e) => e.key === 'Enter' && add(typed)}
        aria-label="App name"
      />
      <button class="btn" onclick={() => add(typed)} disabled={!typed.trim()}>Add</button>
      <button class="btn" onclick={refresh}>Pick an open app…</button>
    </div>
  </div>

  {#if picking}
    <div class="setting column">
      <div class="picker">
        {#each running.filter((r) => !s.apps[r.app]) as r (r.app)}
          <button class="btn pick" onclick={() => add(r.app)} title={r.path}>
            <span>{r.app}</span><span class="desc">{r.title}</span>
          </button>
        {:else}
          <p class="muted">No other open apps found.</p>
        {/each}
      </div>
      <div><button class="btn subtle" onclick={() => (picking = false)}>Close</button></div>
    </div>
  {/if}

  {#if names.length === 0}
    <div class="setting empty"><span class="muted">No apps yet. Every app uses your main settings.</span></div>
  {/if}

  {#each names as name (name)}
    {@const rule = s.apps[name]}
    <div class="rule" id="app-{name}">
      <div class="setting head" class:open={open === name}>
        <button class="expand" onclick={() => (open = open === name ? null : name)} aria-expanded={open === name}>
          <span class="text">
            <span class="mono">{name}</span>
            <span class="desc">
              {#if !rule.smooth}Off: Glide leaves this app alone{:else if customized(name)}Own feel · {customized(name)} change{customized(name) === 1 ? '' : 's'}{:else}Uses your main settings{/if}
            </span>
          </span>
          <span class="chev" class:up={open === name}><Icon name="chevron-down" /></span>
        </button>
        <button class="btn subtle danger" onclick={() => remove(name)} aria-label="Remove {name}">Remove</button>
      </div>
      {#if open === name}
        <div class="stack body">
          <Toggle
            label="Smooth scrolling in {name}"
            hint={rule.smooth ? undefined : 'Glide leaves this app completely alone.'}
            checked={rule.smooth}
            onchange={(v) => store.update((x) => (x.apps[name].smooth = v))}
          />
          {#if rule.smooth}
            <ProfileEditor
              compact
              params={effective(name)}
              patch={rule.profile}
              set={(k, v) => store.update((x) => ((x.apps[name].profile as any)[k] = v))}
              reset={(k) => store.update((x) => delete x.apps[name].profile[k])}
            />
          {/if}
        </div>
      {/if}
    </div>
  {/each}
</div>

<style>
  .add {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .add input {
    width: 220px;
  }
  .picker {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    gap: 8px;
  }
  .pick {
    height: auto;
    flex-direction: column;
    align-items: flex-start;
    gap: 0;
    padding: 6px 10px;
    overflow: hidden;
  }
  .pick .desc {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .empty {
    min-height: 48px;
  }
  .head {
    padding: 0 8px 0 0;
  }
  .head.open {
    border-bottom-left-radius: 0;
    border-bottom-right-radius: 0;
  }
  .expand {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 62px;
    padding: 11px 8px 11px 16px;
    border: none;
    background: none;
    text-align: left;
  }
  .chev {
    display: flex;
    padding: 8px;
    border-radius: 4px;
  }
  .expand:hover .chev {
    background: var(--nav-hover);
  }
  .chev.up {
    transform: rotate(180deg);
  }
  .body {
    padding: 4px 0 8px 24px;
  }
</style>
