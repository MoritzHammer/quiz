// Farbe und Logo des Quiz, am Bildschirm und am Handy gleich.
import { $ } from '/kit/js/dom.js';

/** Schwarz oder Weiß, je nachdem, was auf der Farbe besser zu lesen ist. */
function readable(color) {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(color.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.179 ? 'black' : 'white';
}

/** color: „#rrggbb“ oder leer, logo: Bild oder leer. Leer heißt: wie immer. */
export function showLook({ color = '', logo = null } = {}) {
  const root = document.documentElement;
  root.toggleAttribute('data-look', Boolean(color));
  if (color) {
    root.style.setProperty('--quiz', color);
    root.style.setProperty('--on-quiz', readable(color));
  }
  const mark = $('.site-header .logo');
  if (!mark) return;
  const old = $('img', mark);
  if ((old?.dataset.logo ?? null) === logo) return;
  old?.remove();
  $('svg', mark).toggleAttribute('hidden', Boolean(logo));
  if (logo) mark.prepend(Object.assign(document.createElement('img'), { src: `/mit/bild/${logo}`, alt: '' }));
  if (logo) $('img', mark).dataset.logo = logo;
}
