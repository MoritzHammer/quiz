// Rangliste und Siegerehrung. Am Ende deckt sich die Tabelle von unten nach oben auf.
import { $, html, render } from '/kit/js/dom.js';
import { chip } from '/mit/avatar.js';

const sorted = (players) => [...players].sort((a, b) => a.rank - b.rank || a.name.localeCompare(b.name, 'de'));

const row = (p) => html`<li class="rank ${p.rank === 1 ? 'is-first' : ''}"><span class="rank-place">${p.rank}</span><span class="grow">${chip(p)}</span><strong class="rank-score">${p.score.toLocaleString('de-DE')}</strong></li>`;

export const table = (players) => html`<ol class="ranks ${players.length > 10 ? 'ranks--two' : ''}">${sorted(players).map(row)}</ol>`;

/** Letzter Platz zuerst. Je weiter oben, desto länger die Spannung. */
export function finale(el, players) {
  const list = sorted(players);
  render(el, html`<ol class="ranks is-finale" data-vars="--rows:${list.length}">${list.map(row)}</ol><p class="stage-winner" role="status"></p>`);
  const rows = [...el.querySelectorAll('.rank')];
  const winners = list.filter((p) => p.rank === 1).map((p) => p.name);
  const quick = matchMedia('(prefers-reduced-motion: reduce)').matches;
  let at = quick ? 0 : 600;
  for (let i = rows.length - 1; i >= 0; i--) {
    setTimeout(() => rows[i].classList.add('is-in'), at);
    if (!quick) at += i > 3 ? 450 : 900 + (3 - i) * 500;
  }
  setTimeout(() => {
    if (!el.isConnected) return;
    $('.stage-winner', el).textContent = winners.length > 1 ? `Gewonnen haben ${winners.join(' und ')}` : `${winners[0]} gewinnt!`;
    if (!quick) confetti(el);
  }, at);
}

function confetti(el) {
  const box = Object.assign(document.createElement('div'), { className: 'confetti' });
  box.setAttribute('aria-hidden', 'true');
  render(box, html`${Array.from({ length: 60 }, (_, i) => html`<span class="bit bit--${i % 4}" data-vars="--x:${Math.random() * 100}vw;--wait:${Math.random() * 1.5}s;--turn:${Math.round(Math.random() * 900)}deg"></span>`)}`);
  el.append(box);
  setTimeout(() => box.remove(), 6000);
}
