<script lang="ts">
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

  async function refresh() {
    picking = true;
    running = await api.runningApps();
  }

  function add(name: string) {
    const key = normalize(name);
    if (!key) return;
    store.update((x) => {
      x.apps[key] ??= { smooth: true, profile: {} };
    });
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

<div class="stack">
  <section class="card">
    <h2>Which apps</h2>
    <p>Choose whether Glide works everywhere or only where you ask.</p>
    <Segmented
      label="Smooth scrolling in"
      value={s.only_listed ? 'listed' : 'all'}
      options={[
        { value: 'all', label: 'Every app', hint: 'Every app except the ones you switch off below. Recommended.' },
        { value: 'listed', label: 'Only apps I list', hint: 'Only the apps below that are switched on.' },
      ]}
      onchange={(v) => store.update((x) => (x.only_listed = v === 'listed'))}
    />
  </section>

  <section class="card">
    <h2>Per-app settings</h2>
    <p>Switch Glide off for a game, or give an app its own feel. Anything you don't change uses your main settings.</p>

    <div class="add">
      <input
        placeholder="App name, e.g. chrome or excel.exe"
        bind:value={typed}
        onkeydown={(e) => e.key === 'Enter' && add(typed)}
        aria-label="App name"
      />
      <button class="btn" onclick={() => add(typed)} disabled={!typed.trim()}>Add</button>
      <button class="btn" onclick={refresh}>Pick an open app…</button>
    </div>

    {#if picking}
      <div class="picker">
        {#each running.filter((r) => !s.apps[r.app]) as r (r.app)}
          <button class="pick" onclick={() => add(r.app)} title={r.path}>
            <b>{r.app}</b><span>{r.title}</span>
          </button>
        {:else}
          <p class="muted">No other open apps found.</p>
        {/each}
        <button class="btn link" onclick={() => (picking = false)}>Close</button>
      </div>
    {/if}

    {#if names.length === 0}
      <p class="empty">No apps yet. Every app uses your main settings.</p>
    {/if}

    <ul>
      {#each names as name (name)}
        {@const rule = s.apps[name]}
        <li class:open={open === name}>
          <div class="row">
            <button class="name" onclick={() => (open = open === name ? null : name)} aria-expanded={open === name}>
              <b class="mono">{name}</b>
              {#if !rule.smooth}
                <span class="chip">Off</span>
              {:else if customized(name)}
                <span class="chip accent">Custom feel · {customized(name)}</span>
              {:else}
                <span class="chip">Main settings</span>
              {/if}
            </button>
            <button class="btn link danger" onclick={() => remove(name)} aria-label="Remove {name}">Remove</button>
          </div>
          {#if open === name}
            <div class="detail">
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
        </li>
      {/each}
    </ul>
  </section>
</div>

<style>
  .add {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  input {
    flex: 1;
    min-width: 200px;
    padding: 7px 12px;
    border-radius: var(--radius-sm);
    border: 1px solid var(--line);
    background: var(--panel-2);
  }
  .picker {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
    gap: 8px;
    margin-top: 12px;
    padding: 12px;
    border-radius: var(--radius-sm);
    background: var(--panel-2);
  }
  .pick {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    text-align: left;
    padding: 8px 10px;
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    background: var(--panel);
    cursor: pointer;
    overflow: hidden;
  }
  .pick span {
    font-size: 12px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 100%;
  }
  .empty {
    margin-top: 16px;
    color: var(--muted);
  }
  ul {
    list-style: none;
    padding: 0;
    margin: 16px 0 0;
  }
  li {
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    margin-bottom: 8px;
  }
  li.open {
    border-color: var(--accent);
  }
  .row {
    display: flex;
    align-items: center;
    padding: 4px 8px 4px 4px;
  }
  .name {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px;
    border: none;
    background: none;
    cursor: pointer;
    text-align: left;
  }
  .detail {
    padding: 0 16px 12px;
    border-top: 1px solid var(--line);
  }
</style>
