// Gesicherte Quizze: ansehen, zurückholen, von Hand sichern, löschen. Der Server sichert auch von selbst.
import { api } from '/kit/js/api.js';
import { $, html, render } from '/kit/js/dom.js';
import { confirmDialog, openModal, toast } from '/kit/js/ui.js';
import { quizName } from '/mit/name.js';
import { here } from '/mit/platz.js';

const many = (n, one, more) => (n === 1 ? `1 ${one}` : `${n} ${more}`);
const when = (at) => new Date(at).toLocaleString('de-DE', { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' });
const phaseName = (phase) => (phase === 'lobby' || phase === 'schreiben' ? 'vor dem Start' : phase === 'ende' ? 'zu Ende' : 'mitten im Spiel');
const about = (s) => `${s.note}. ${many(s.players, 'Mitspieler', 'Mitspieler')}, ${many(s.questions, 'Frage', 'Fragen')}, ${phaseName(s.phase)}.`;

const row = (s) => html`<li class="list-row"><span class="grow card-main"><span class="list-row-title">${when(s.created_at)} Uhr</span><span class="body-copy">${about(s)}</span></span>
  <button type="button" class="btn" data-back="${s.id}" aria-label="Stand vom ${when(s.created_at)} Uhr zurückholen">Zurückholen</button>${s.kind === 'auto' ? '' : html`<button type="button" class="btn" data-drop="${s.id}" aria-label="Sicherung vom ${when(s.created_at)} Uhr löschen">Löschen</button>`}</li>`;

/** Ein Quiz mit allen seinen Ständen. Die automatischen sind eingeklappt, wenn es andere gibt. */
function group(saves, running) {
  const [kept, auto] = [saves.filter((s) => s.kind !== 'auto'), saves.filter((s) => s.kind === 'auto')];
  const { name, code } = saves[0];
  return html`<section class="stack stack--tight"><h3 class="panel-title">${quizName(name)}, Code ${code}${running ? ' (läuft gerade)' : ''}</h3>
    ${kept.length ? html`<ul class="list">${kept.map(row)}</ul>` : ''}
    ${auto.length ? html`<details><summary class="btn">Automatisch gesichert (${auto.length})</summary><ul class="list">${auto.map(row)}</ul></details>` : ''}</section>`;
}

/** running: das laufende Quiz oder null. onBack(code) läuft, wenn eines zurückgeholt wurde. */
export async function openArchive(running, onBack) {
  const attempt = async (work) => { try { await work(); return true; } catch (err) { toast(err.message, { kind: 'error' }); return false; } };
  let saves = [];
  const load = () => attempt(async () => { saves = await api.get('/api/archiv'); });
  if (!await load()) return;
  const modal = openModal({ title: 'Archiv', size: 'small', body: html`<div class="stack" data-archive></div>` });
  const host = $('[data-archive]', modal.el);
  const draw = () => {
    const codes = [...new Set(saves.map((s) => s.code))].sort((a, b) => (b === running?.code) - (a === running?.code));
    render(host, html`<p class="body-copy">Jedes Quiz wird von selbst gesichert: alle zehn Minuten, vor dem Start und beim Beenden. Mit Spielstand, Mitspielern, Fragen und Fotos.</p>
      ${running ? html`<button type="button" class="btn btn--primary" data-keep>Jetzt sichern</button>` : ''}
      ${codes.length ? codes.map((c) => group(saves.filter((s) => s.code === c), c === running?.code)) : html`<p class="hint">Noch ist nichts gesichert.</p>`}`);
  };
  // Sonst wäre der Fokus weg, und Escape schlösse den Dialog nicht mehr.
  const redraw = () => { draw(); ($('button', host) ?? $('[data-close]', modal.el)).focus(); };
  draw();
  host.addEventListener('click', async (e) => {
    const btn = e.target.closest('button');
    if (!btn) return;
    if (btn.matches('[data-keep]')) {
      btn.disabled = true;
      $('[data-close]', modal.el).focus();
      if (await attempt(() => api.post(here('/api/archiv')))) toast('Gesichert. Dieser Stand bleibt, bis du ihn löschst.');
      if (await load()) redraw();
      return;
    }
    const save = saves.find((s) => s.id === Number(btn.dataset.back ?? btn.dataset.drop));
    if (!save) return;
    if (btn.dataset.drop) {
      if (!await confirmDialog({ title: 'Sicherung löschen?', message: `Der Stand vom ${when(save.created_at)} Uhr ist dann endgültig weg.`, confirmLabel: 'Löschen', danger: true })) return;
      if (await attempt(() => api.del(`/api/archiv/${save.id}`)) && await load()) redraw();
      return;
    }
    const same = running?.code === save.code;
    const message = same ? `Alles, was danach passiert ist, gilt nicht mehr. Der Stand von jetzt wird vorher gesichert.` : 'Das Quiz geht genau dort weiter. Wer dabei war, ist wieder drin.';
    if (!await confirmDialog({ title: `Zurück zum ${when(save.created_at)} Uhr?`, message, confirmLabel: 'Zurückholen' })) return;
    let code;
    if (!await attempt(async () => { ({ code } = await api.post(`/api/archiv/${save.id}/zurueck`)); })) return;
    modal.close();
    toast('Das Quiz ist wieder da.');
    onBack(code);
  });
}

/** Auf der Startseite, sobald es etwas zurückzuholen gibt. */
export async function archiveLink(host, signal, onBack) {
  const saves = await api.get('/api/archiv', { signal }).catch(() => []);
  if (!saves.length || !host.isConnected) return;
  const last = saves.find((s) => s.kind === 'beendet') ?? saves[0];
  render(host, html`<section class="start stack stack--tight"><h2 class="panel-title">Archiv</h2><p class="body-copy">Zuletzt gesichert: ${quizName(last.name)}, ${when(last.created_at)} Uhr. Aus Versehen beendet? Hier holst du es zurück.</p>
    <button type="button" class="btn" data-open-archive>Archiv öffnen</button></section>`);
  $('[data-open-archive]', host).addEventListener('click', () => openArchive(null, onBack));
}
