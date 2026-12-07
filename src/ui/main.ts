import { mount, type Component } from 'svelte';
import './app.css';
import { inTauri } from './lib/ipc';
import './lib/theme';

// One bundle, two windows: the settings window ("main") and the tray flyout ("flyout").
// In a plain browser (`npm run dev`), open /#flyout to preview the flyout.
async function start() {
  let label = location.hash === '#flyout' ? 'flyout' : 'main';
  if (inTauri) {
    const { getCurrentWebviewWindow } = await import('@tauri-apps/api/webviewWindow');
    label = getCurrentWebviewWindow().label;
  }
  document.documentElement.dataset.window = label;
  const Root: Component =
    label === 'flyout' ? (await import('./Flyout.svelte')).default : (await import('./App.svelte')).default;
  mount(Root, { target: document.getElementById('app')! });
}

start();
