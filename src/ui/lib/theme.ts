import type { Theme } from './types';

// Paints `data-theme` on <html>, which picks the light or dark tokens in app.css.
// "system" follows Windows, live, as the user flips it.
const media = window.matchMedia('(prefers-color-scheme: dark)');
let current: Theme = 'system';

function paint() {
  const dark = current === 'dark' || (current === 'system' && media.matches);
  document.documentElement.dataset.theme = dark ? 'dark' : 'light';
}

media.addEventListener('change', paint);
paint();

export function setTheme(theme: Theme | undefined) {
  current = theme ?? 'system';
  paint();
}
