// Fragen dieses Quiz speichern und gespeicherte wieder dazunehmen.
import { api } from '/kit/js/api.js';
import { $, html, render } from '/kit/js/dom.js';
import { confirmDialog, openModal, toast } from '/kit/js/ui.js';
import { here } from '/mit/platz.js';

const count = (n) => (n === 1 ? '1 Frage' : `${n} Fragen`);
const day = (at) => new Date(at).toLocaleDateString('de-DE', { day: 'numeric', month: 'long', year: 'numeric' });

/** current(): der neueste Stand vom Bildschirm. attempt(work): führt aus, zeigt Fehler und sagt, ob es geklappt hat. */
export async function openSets(current, attempt) {
  let sets = await api.get('/api/saetze');
  let inside = current().stock.map((s) => s.id);
  const lobby = current().phase === 'lobby';
  const modal = openModal({ title: 'Gespeicherte Fragen', size: 'small', body: html`<div class="stack" data-sets></div>` });
  const host = $('[data-sets]', modal.el);
  const draw = () => {
    const { written } = current();
    render(host, html`<p class="body-copy">Heb die Fragen dieses Quiz auf und nimm sie in einem anderen wieder dazu, zum Beispiel mit einer neuen Runde. Fotos, Wahrheiten und Pflichten sind dabei.</p>
      ${written ? html`<button type="button" class="btn btn--primary" data-save>Fragen speichern (${written})</button>` : html`<p class="hint">In diesem Quiz ist noch nichts geschrieben.</p>`}
      ${sets.length ? html`<ul class="list">${sets.map((s) => html`<li class="list-row"><span class="grow card-main"><span class="list-row-title">${s.name || 'Quiz'}</span><span class="meta-label">${count(s.questions)}, ${day(s.created_at)}</span></span>
        ${lobby ? html`<button type="button" class="btn" data-set="${s.id}" aria-pressed="${inside.includes(s.id)}" aria-label="${s.name || 'Quiz'} vom ${day(s.created_at)} ${inside.includes(s.id) ? 'herausnehmen' : 'dazunehmen'}">${inside.includes(s.id) ? 'Herausnehmen' : 'Dazunehmen'}</button>` : ''}
        <button type="button" class="btn" data-drop="${s.id}" aria-label="${s.name || 'Quiz'} vom ${day(s.created_at)} löschen">Löschen</button></li>`)}</ul>` : ''}`);
  };
  draw();
  host.addEventListener('click', async (e) => {
    const btn = e.target.closest('button');
    if (!btn) return;
    btn.disabled = true;
    const { set, drop } = btn.dataset;
    const id = Number(set ?? drop);
    let done = false;
    if (set) {
      const out = inside.includes(id);
      done = await attempt(() => (out ? api.del(here(`/api/spiel/vorrat/${id}`)) : api.post(here('/api/spiel/vorrat'), { id })));
      if (done) inside = out ? inside.filter((i) => i !== id) : [...inside, id];
    } else if (drop) {
      const sure = await confirmDialog({ title: 'Gespeicherte Fragen löschen?', message: 'In Quizzen, in denen sie schon dabei sind, bleiben sie.', confirmLabel: 'Löschen', danger: true });
      done = sure && await attempt(() => api.del(`/api/saetze/${id}`));
    } else {
      done = await attempt(() => api.post(here('/api/spiel/saetze')));
      if (done) toast('Fragen gespeichert.');
    }
    if (done) sets = await api.get('/api/saetze').catch(() => sets);
    if (!host.isConnected) return;
    draw();
    // Neu gezeichnet ist der Knopf weg. Der Fokus bleibt im Fenster, sonst schließt Escape es nicht.
    (set && $(`[data-set="${id}"]`, host) || $('[data-close]', modal.el)).focus();
  });
}
