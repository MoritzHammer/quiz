// Rückblick zum Teilen: Rangliste, Preise und die besten Fragen. Der Schlüssel steht hinter dem # und damit in keinem Protokoll.
import { api } from '/kit/js/api.js';
import { $, html, render } from '/kit/js/dom.js';
import { initTheme } from '/kit/js/theme.js';
import { chip } from './avatar.js';
import { showName } from './name.js';

initTheme();
const root = $('#view-root');

const solution = ({ text, number, unit }) => (number === undefined ? text : `${number.toLocaleString('de-DE')} ${unit}`);

function draw({ created_at: at, game }) {
  const day = new Date(at).toLocaleDateString('de-DE', { day: 'numeric', month: 'long', year: 'numeric' });
  // Rückblicke von vor Version 0.1.4 kennen keinen Namen.
  const name = game.name ?? 'Silvesterquiz';
  showName(name, 'Rückblick');
  render(root, html`<div class="stack recap">
    <header class="stack stack--tight"><p class="meta-label">${day}</p><h1 class="section-title">${name || 'Unser Quiz'}</h1></header>
    <section class="stack stack--tight"><h2 class="panel-title">Rangliste</h2>
      <ol class="list">${game.players.map((p) => html`<li class="list-row ${p.rank === 1 ? 'is-first' : ''}"><strong class="recap-rank">${p.rank}</strong><span class="grow">${chip(p)}</span><span>${p.score.toLocaleString('de-DE')}</span></li>`)}</ol></section>
    ${game.prizes.length ? html`<section class="stack stack--tight"><h2 class="panel-title">Preise</h2>
      <ul class="list">${game.prizes.map((p) => html`<li class="recap-item"><span class="meta-label">${p.title}</span><div class="seats">${p.who.map((w) => chip(w))}</div><span>${p.text}</span></li>`)}</ul></section>` : ''}
    ${game.questions.length ? html`<section class="stack stack--tight"><h2 class="panel-title">Die besten Fragen</h2>
      <ul class="list">${game.questions.map((q) => html`<li class="recap-item">${q.image ? html`<img class="photo" src="/mit/bild/${q.image}?gross=1" alt="Foto zur Frage" loading="lazy">` : ''}
        <h3 class="serif-heading">${q.title}</h3><strong>${solution(q.answer)}</strong>
        <span class="meta-label">Von ${q.author}${q.asked ? `, ${q.right} von ${q.asked} lagen richtig` : ''}</span></li>`)}</ul></section>` : ''}
  </div>`);
}

async function start() {
  try {
    draw(await api.get(`/mit/api/rueckblick/${encodeURIComponent(location.hash.slice(1) || 'keiner')}`));
  } catch (err) {
    render(root, html`<div class="state-box"><h1 class="section-title">Kein Rückblick</h1><p class="body-copy">${err.status === 404 ? 'Diesen Rückblick gibt es nicht oder nicht mehr.' : err.message}</p><button type="button" class="btn" data-again>Noch einmal versuchen</button></div>`);
    $('[data-again]', root).addEventListener('click', start);
  }
}
addEventListener('hashchange', start);
start();
