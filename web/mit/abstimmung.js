// Abstimmung am Handy: jemanden aus der Runde wählen und sehen, wen es getroffen hat.
import { html } from '/kit/js/dom.js';
import { chip, from } from './avatar.js';
import { betResult } from './runde.js';
import { either } from './worte.js';

export const ballot = ({ people, me }) => html`<div class="ballot">${people.map((p) => html`<button type="button" class="btn ${me.answer === p.id ? 'is-mine' : ''}" data-answer="${p.id}" disabled>${chip(p)}</button>`)}</div>`;

export function pollResult({ me, question }) {
  const { elected } = question;
  const title = me.gained ? 'Du wurdest gewählt' : elected.length ? elected.join(' und ') : 'Niemand hat abgestimmt';
  return html`<div class="stack"><div class="verdict verdict--${me.gained ? 'right' : 'calm'} stack stack--tight center"><h1 class="section-title">${title}</h1>
      ${me.gained ? html`<p class="panel-title">+${me.gained} Punkte</p><p>${either('Dafür trinkst du gleich.', 'Dafür wartet gleich eine kleine Aufgabe.')}</p>` : elected.length ? html`<p>${elected.length === 1 ? 'Hat' : 'Haben'} die meisten Stimmen.</p>` : ''}${betResult(me)}</div>${from(question)}</div>`;
}
