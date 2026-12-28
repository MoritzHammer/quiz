// Rangliste und Siegerehrung. Am Ende fährt die Tabelle von unten nach oben und deckt dabei Platz für Platz auf.
import { render } from '/kit/js/dom.js';
import { chip } from '/mit/avatar.js';
import { play } from './ton.js';
import { html, locale, t } from '/mit/sprache.js';

const sorted = (players) => [...players].sort((a, b) => a.rank - b.rank || a.name.localeCompare(b.name, 'de'));

const row = (p) => html`<li class="rank ${p.rank === 1 ? 'is-first' : ''}"><span class="rank-place">${p.rank}</span><span class="grow">${chip(p)}</span><strong class="rank-score">${p.score.toLocaleString(locale())}</strong></li>`;

/** Große Zeilen in einem Kasten zum Scrollen. */
const box = (players, extra = '') => html`<ol class="ranks ${extra}" tabindex="0" aria-label="Rangliste">${sorted(players).map(row)}</ol>`;

export const table = (players) => box(players);

/** Letzter Platz zuerst. Je weiter oben, desto länger die Spannung. Danach kann man frei scrollen. */
export function finale(el, players, onWinner) {
  render(el, box(players, 'is-finale'));
  const list = el.firstElementChild;
  const rows = [...list.children];
  const winners = sorted(players).filter((p) => p.rank === 1).map((p) => p.name);
  const quick = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const show = (i) => {
    if (!el.isConnected) return;
    play('drum');
    if (i > 0 && i <= 3) play('roll', 1 + (4 - i) * 0.5);
    rows[i].classList.add('is-in');
    // Die neue Zeile steht oben im Bild, alle bisherigen rutschen nach unten.
    list.scrollTo({ top: rows[i].offsetTop - list.offsetTop - rows[i].offsetHeight / 2, behavior: quick ? 'instant' : 'smooth' });
  };
  list.scrollTop = list.scrollHeight;
  let at = quick ? 0 : 600;
  for (let i = rows.length - 1; i >= 0; i--) {
    setTimeout(show, at, i);
    if (!quick) at += i > 3 ? 700 : 1100 + (3 - i) * 500;
  }
  setTimeout(() => {
    if (!el.isConnected) return;
    onWinner(winners.length > 1 ? t`${winners.join(t(' und '))} gewinnen!` : t`${winners[0]} gewinnt!`);
    play('cheer');
    if (!quick) confetti(el);
  }, at);
}

export function confetti(el) {
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;
  const layer = Object.assign(document.createElement('div'), { className: 'confetti' });
  layer.setAttribute('aria-hidden', 'true');
  render(layer, html`${Array.from({ length: 60 }, (_, i) => html`<span class="bit bit--${i % 4}" data-vars="--x:${Math.random() * 100}vw;--wait:${Math.random() * 1.5}s;--turn:${Math.round(Math.random() * 900)}deg"></span>`)}`);
  el.append(layer);
  setTimeout(() => layer.remove(), 6000);
}
