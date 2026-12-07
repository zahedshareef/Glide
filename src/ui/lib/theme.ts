import { demo, fromHost } from './ipc';
import type { Theme } from './types';

// Paints `data-theme` on <html>, which picks the light or dark tokens in app.css.
// "system" follows Windows, live, as the user flips it.
const media = window.matchMedia('(prefers-color-scheme: dark)');
let current: Theme = 'system';

// In the website's demo, "Windows setting" means the page's own light/dark choice.
let host: 'light' | 'dark' | null = null;
if (demo) {
  const t = new URLSearchParams(location.search).get('theme');
  if (t === 'light' || t === 'dark') host = t;
  fromHost((m) => {
    if (m.theme === 'light' || m.theme === 'dark') {
      host = m.theme;
      paint();
    }
  });
}

function paint() {
  const system = host ? host === 'dark' : media.matches;
  const dark = current === 'dark' || (current === 'system' && system);
  document.documentElement.dataset.theme = dark ? 'dark' : 'light';
}

media.addEventListener('change', paint);
paint();

export function setTheme(theme: Theme | undefined) {
  current = theme ?? 'system';
  paint();
}
