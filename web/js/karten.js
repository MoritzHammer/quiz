// Karten: Kategorien und der Vorrat an Strafen.
import { api } from '/kit/js/api.js';
import { $, html, render } from '/kit/js/dom.js';
import { haptic } from '/kit/js/touch.js';
import { openModal, toast } from '/kit/js/ui.js';
import { share } from '/mit/steuern.js';

export const KINDS = { kategorie: 'Kategorie', wahrheit: 'Wahrheit', pflicht: 'Pflicht', ersatz: 'Ohne Alkohol', schlagzeile: 'Schlagzeile' };
const PLURAL = { kategorie: 'Kategorien', wahrheit: 'Wahrheit', pflicht: 'Pflicht', ersatz: 'Ohne Alkohol', schlagzeile: 'Schlagzeilen' };
const INFO = {
  kategorie: 'Jeder denkt sich Fragen zu zufälligen Kategorien aus. Welche drankommen, suchst du beim Eröffnen aus.',
  wahrheit: 'Vorrat, falls die Fragen der Mitspieler ausgehen.',
  pflicht: 'Vorrat, falls die Aufgaben der Mitspieler ausgehen.',
  ersatz: 'Kleine Aufgaben für alle, die ohne Alkohol spielen. Sie machen das, statt zu trinken.',
  schlagzeile: 'Jeder bekommt eine und lädt ein passendes Foto hoch. Aus {Name} wird der Name der Person. Gilt auch im offenen Spiel für alle, die noch eine ziehen.',
};

export async function cardsView({ root, query, signal }) {
  const kind = KINDS[query.get('art')] ? query.get('art') : 'kategorie';
  let cards = [];
  const load = async () => {
    cards = await api.get('/api/karten', { signal });
    const mine = cards.filter((c) => c.kind === kind);
    render(root, html`
      <div class="page-head"><h1 class="section-title">Karten</h1>
        <div class="seg-group" role="group" aria-label="Art">${Object.entries(PLURAL).map(([key, label]) => html`<button type="button" data-kind="${key}" aria-pressed="${key === kind}">${label}</button>`)}</div></div>
      <div class="stack"><p class="body-copy">${INFO[kind]}</p>
      ${kind === 'kategorie' ? html`<div class="row"><button type="button" class="btn" data-share>Geheimer Link</button></div>` : ''}
      ${mine.length ? html`<ul class="list">${mine.map((c) => html`<li><button type="button" class="list-row" data-id="${c.id}" title="Karte bearbeiten">
        <span class="grow card-main"><span class="list-row-title">${c.title}</span>${c.hint ? html`<span class="meta-label">${c.hint}</span>` : ''}</span></button></li>`)}</ul>`
    : html`<div class="state-box"><h2 class="panel-title">Keine Karten</h2><p class="body-copy">Mit „+ Karte“ legst du eine an.</p></div>`}</div>`);
  };
  root.addEventListener('click', (e) => {
    const btn = e.target.closest('button');
    if (btn?.matches('[data-share]')) openLink();
    if (btn?.dataset.kind) location.hash = `#/karten?art=${btn.dataset.kind}`;
    if (btn?.dataset.id) openCard({ card: cards.find((c) => c.id === Number(btn.dataset.id)), onSaved: load });
  });
  await load();
  if (query.has('karte')) {
    history.replaceState(history.state, '', `#/karten?art=${kind}`);
    $(`[data-id="${Number(query.get('karte'))}"]`, root)?.click();
  }
}

/** Geheimer Link: Andere bearbeiten die Kategorien ohne Anmeldung, bis man ihn abschaltet. */
async function openLink(known) {
  const work = async (run) => { try { return await run(); } catch (err) { toast(err.message, { kind: 'error' }); return null; } };
  const found = known ?? await work(() => api.get('/api/kategorien-link'));
  if (!found) return;
  const { url } = found;
  const modal = openModal({
    title: 'Geheimer Link', size: 'small',
    body: html`<div class="stack"><p class="body-copy">${url ? 'Der Link ist an.' : 'Der Link ist aus.'} Wer ihn hat, sieht, ergänzt und ändert deine Kategorien ohne Anmeldung. Löschen und alles andere kannst nur du.</p>
      ${url ? html`<p class="body-copy secret-link"><a href="${url}">${url}</a></p>` : ''}
      <div class="form-actions">${url ? html`<button type="button" class="btn btn--danger" data-off>Abschalten</button><button type="button" class="btn btn--primary" data-send>Verschicken</button>` : html`<button type="button" class="btn btn--primary" data-on>Einschalten</button>`}</div></div>`,
  });
  modal.el.addEventListener('click', async (e) => {
    const btn = e.target.closest('[data-on], [data-off], [data-send]');
    if (!btn) return;
    if (btn.matches('[data-send]')) { await share(url, 'Hilf mir bei den Kategorien für unser Quiz.'); return; }
    btn.disabled = true;
    const on = btn.matches('[data-on]');
    const next = await work(async () => (on ? api.post('/api/kategorien-link') : (await api.del('/api/kategorien-link'), { url: null })));
    if (!next) { btn.disabled = false; return; }
    modal.close();
    if (on) openLink(next); else toast('Der Link ist abgeschaltet.');
  });
}

export function openCard({ card = null, onSaved }) {
  const shownKind = new URLSearchParams(location.hash.split('?')[1]).get('art');
  const kind = card?.kind ?? (KINDS[shownKind] ? shownKind : 'kategorie');
  const modal = openModal({
    title: card ? 'Karte bearbeiten' : 'Neue Karte', size: 'small', focus: '#card-title',
    body: html`<form class="stack">
      <div class="field"><label for="card-kind">Art</label><select class="select" id="card-kind">${Object.entries(KINDS).map(([key, label]) => html`<option value="${key}" ${key === kind ? html`selected` : ''}>${label}</option>`)}</select></div>
      <div class="field"><label for="card-title">Text</label><input class="input" id="card-title" required autocomplete="off" value="${card?.title}"></div>
      <div class="field" data-hint><label for="card-hint">Hinweis oder Beispiel</label><input class="input" id="card-hint" maxlength="160" autocomplete="off" value="${card?.hint}"></div>
      <div class="field" data-hint><label for="card-question">Feste Frage (freiwillig)</label><input class="input" id="card-question" maxlength="120" autocomplete="off" placeholder="Was davon ist {Name} passiert?" value="${card?.question}">
        <p class="hint">Dann schreiben alle nur noch die Antworten. Aus {Name} wird der Name der Person.</p></div>
      <div class="form-actions">${card ? html`<button type="button" class="btn btn--danger" data-delete>Löschen</button>` : ''}<button class="btn btn--primary">Speichern</button></div>
    </form>`,
  });
  const el = (sel) => $(sel, modal.el);
  const sync = () => {
    const category = el('#card-kind').value === 'kategorie';
    for (const field of modal.el.querySelectorAll('[data-hint]')) field.hidden = !category;
    el('#card-title').maxLength = category ? 40 : 160;
  };
  el('#card-kind').addEventListener('change', sync);
  sync();

  const save = async (work) => {
    const buttons = modal.el.querySelectorAll('.form-actions button');
    for (const b of buttons) b.disabled = true;
    try {
      await work();
      modal.close();
      haptic('success');
      await onSaved();
    } catch (err) {
      for (const b of buttons) b.disabled = false;
      if (err.name !== 'AbortError') toast(err.message, { kind: 'error' });
    }
  };
  el('form').addEventListener('submit', (e) => {
    e.preventDefault();
    const body = { kind: el('#card-kind').value, title: el('#card-title').value, hint: el('#card-hint').value, question: el('#card-question').value };
    save(() => (card ? api.put(`/api/karten/${card.id}`, body) : api.post('/api/karten', body)));
  });
  el('[data-delete]')?.addEventListener('click', () => save(async () => {
    await api.del(`/api/karten/${card.id}`);
    toast('Karte gelöscht.', { actionLabel: 'Rückgängig', onAction: async () => { await api.post(`/api/karten/${card.id}/restore`); await onSaved(); } });
  }));
}
