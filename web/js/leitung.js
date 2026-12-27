// Dialoge der Spielleitung: Einstellungen vor dem Start, Mitspieler entfernen, Spiel beenden.
import { api } from '/kit/js/api.js';
import { $, html } from '/kit/js/dom.js';
import { confirmDialog, openModal, toast } from '/kit/js/ui.js';
import { chip } from '/mit/avatar.js';
import { sipsText } from './regeln.js';

const sips = [1, 2, 3, 4, 5].map((n) => [n, sipsText(n)]);
const range = (n) => Array.from({ length: n }, (_, i) => [i + 1, String(i + 1)]);

export function openRules({ rules, max_rounds: max }) {
  const fields = [
    ['seconds', 'Timer je Frage', [10, 15, 20, 30, 45, 60].map((n) => [n, `${n} Sekunden`])],
    ['rounds', 'Kategorien', range(max)],
    ['per_player', 'Fragen, die jeder schreibt', range(5)],
    ['questions', 'Fragen, die gespielt werden', [[0, 'Alle'], ...[10, 15, 20, 30, 40, 60].map((n) => [n, `Höchstens ${n}, von jedem gleich viele`])]],
    ['losers', 'Wahrheit oder Pflicht je Frage', [[0, 'Niemand'], ...[1, 2, 3, 4, 5].map((n) => [n, n === 1 ? '1 Person, die falsch lag' : `${n} Personen, die falsch lagen`]), [20, 'Alle, die falsch lagen']]],
    ['rest_sips', 'Alle anderen, die falsch lagen, trinken', [[0, 'Nichts'], ...sips]],
    ['sips', 'Wer Wahrheit und Pflicht nicht will, trinkt', sips],
  ];
  const modal = openModal({
    title: 'Einstellungen', size: 'small', focus: '#rule-seconds',
    body: html`<form class="stack">${fields.map(([key, label, options]) => html`<div class="field"><label for="rule-${key}">${label}</label>
      <select class="select" id="rule-${key}">${options.map(([value, text]) => html`<option value="${value}" ${value === rules[key] ? html`selected` : ''}>${text}</option>`)}</select></div>`)}
      <div class="form-actions"><button class="btn btn--primary">Speichern</button></div></form>`,
  });
  $('form', modal.el).addEventListener('submit', async (e) => {
    e.preventDefault();
    try {
      await api.put('/api/spiel/regeln', Object.fromEntries(fields.map(([key]) => [key, Number($(`#rule-${key}`, modal.el).value)])));
      modal.close();
    } catch (err) { toast(err.message, { kind: 'error' }); }
  });
}

export function openManage({ players }) {
  const modal = openModal({
    title: 'Verwalten', size: 'small',
    body: html`${players.length ? html`<ul class="list">${players.map((p) => html`<li class="list-row"><span class="grow">${chip(p)}</span>${p.online ? '' : html`<span class="badge">Nicht verbunden</span>`}<button type="button" class="btn" data-kick="${p.id}" aria-label="${p.name} entfernen">Entfernen</button></li>`)}</ul>` : html`<p class="body-copy">Noch ist niemand dabei.</p>`}
      <div class="form-actions"><button type="button" class="btn btn--danger" data-end>Spiel beenden</button></div>`,
  });
  modal.el.addEventListener('click', async (e) => {
    const btn = e.target.closest('[data-kick], [data-end]');
    if (!btn) return;
    const player = players.find((p) => p.id === Number(btn.dataset.kick));
    const ok = await confirmDialog(player
      ? { title: 'Mitspieler entfernen?', message: `${player.name} verliert alle Punkte und müsste neu beitreten.`, confirmLabel: 'Entfernen', danger: true }
      : { title: 'Spiel beenden?', message: 'Punkte, Fragen und Strafen dieses Spiels sind dann weg.', confirmLabel: 'Spiel beenden', danger: true });
    if (!ok) return;
    try {
      await api.del(player ? `/api/spiel/spieler/${player.id}` : '/api/spiel');
      modal.close();
    } catch (err) { toast(err.message, { kind: 'error' }); }
  });
}
