// Emojis für den großen Bildschirm: die Leiste am Handy und das Fliegen am Bildschirm.
import { api } from '/kit/js/api.js';
import { render } from '/kit/js/dom.js';
import { haptic } from '/kit/js/touch.js';
import { here } from './platz.js';
import { html, locale, t } from './sprache.js';

/** Die Reihenfolge kennt auch der Server, siehe zuschauer.rs. */
const EMOJIS = [['😂', 'Lachen'], ['🔥', 'Feuer'], ['👏', 'Applaus'], ['😱', 'Schock'], ['🍻', 'Prost'], ['❤️', 'Herz'],
  ['👎', 'Daumen runter'], ['🤮', 'Würgen'], ['💩', 'Kackhaufen'], ['😡', 'Wut'], ['🥱', 'Gähnen'], ['🤡', 'Clown']];
const COOLDOWN = 700;
const FLIGHT = 3500;
/** Mehr auf einmal wäre nur noch Gewusel. */
const MOST = 12;

/** Leiste am unteren Rand. Zu schnelles Drücken verpufft, statt einen Fehler zu zeigen. Zurück kommt, was sie in der Sprache des Quiz beschriftet. */
export function reactionBar(el) {
  let last = 0;
  let drawn = '';
  const draw = () => {
    if (drawn === locale()) return;
    drawn = locale();
    render(el, html`<div class="wrap react-row">${EMOJIS.map(([sign, label], i) => html`<button type="button" class="react" data-emoji="${i}" aria-label="${t(label)} an den großen Bildschirm schicken">${sign}</button>`)}</div>`);
  };
  el.addEventListener('click', (e) => {
    const emoji = e.target.closest('[data-emoji]')?.dataset.emoji;
    if (emoji === undefined || Date.now() - last < COOLDOWN) return;
    last = Date.now();
    haptic('press');
    api.post(here('/mit/api/reaktion'), { emoji: Number(emoji) }).catch(() => {});
  });
  return draw;
}

/** Lässt neue Emojis an den Rändern des Bildschirms aufsteigen, damit die Mitte lesbar bleibt. Was beim Öffnen schon da war, zählt nicht. */
export function flyer(host) {
  const layer = Object.assign(document.createElement('div'), { className: 'flight' });
  layer.setAttribute('aria-hidden', 'true');
  host.append(layer);
  let seen = null;
  return (reactions, players, quiet) => {
    const newest = reactions.at(-1)?.n ?? 0;
    // Nach einem Neustart zählt der Server wieder von vorn.
    const from = seen === null || newest < seen ? newest : seen;
    seen = newest;
    if (quiet) return;
    for (const r of reactions.filter((o) => o.n > from)) {
      if (layer.childElementCount >= MOST) return;
      const bit = Object.assign(document.createElement('div'), { className: 'fly' });
      bit.style.setProperty('--x', `${(Math.random() < 0.5 ? 1 : 89) + Math.random() * 4}vw`);
      bit.style.setProperty('--drift', `${Math.random() * 3 - 1.5}vw`);
      render(bit, html`<span class="fly-sign">${EMOJIS[r.emoji]?.[0]}</span><span class="fly-name">${players.find((p) => p.id === r.id)?.name}</span>`);
      layer.append(bit);
      setTimeout(() => bit.remove(), FLIGHT);
    }
  };
}
