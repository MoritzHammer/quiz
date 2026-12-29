// Admin-Handy: Wer es hat, steuert das Spiel von seinem Platz aus, wie mit einer Fernbedienung.
import { api } from '/kit/js/api.js';
import { $, html, render } from '/kit/js/dom.js';
import { confirmDialog, openModal, toast } from '/kit/js/ui.js';
import { chip } from './avatar.js';
import { serverNow } from './live.js';

/** So lange ist der Knopf nach jedem Wechsel gesperrt, sonst trifft ein doppelter Druck schon das Nächste. */
const LOCK_MS = 900;

function label(s) {
  if (s.paused) return 'Weiterspielen';
  if (s.phase === 'strafe') return s.victim.choice ? 'Weiter' : 'Überspringen';
  return {
    lobby: 'Spiel starten', schreiben: 'Spielphase starten', wette: 'Zur Frage', frage: 'Auflösen', schlagzeile: 'Auflösen', tippen: 'Beenden',
  }[s.phase] ?? 'Weiter';
}

/** Was sich nicht zurücknehmen lässt, fragt vorher nach. */
function ask(s) {
  if (s.paused) return s.paused.until > serverNow() && !s.paused.trial ? { title: 'Countdown abbrechen?', message: 'Dann zählt das Spiel nicht noch einmal herunter.', confirmLabel: 'Weiterspielen' } : null;
  const open = (s.writers ?? []).filter((w) => !w.ready).map((w) => w.name);
  if (s.phase === 'lobby') return { title: 'Spiel jetzt starten?', message: 'Das gilt für alle. Danach stehen Kategorien und Einstellungen fest.', confirmLabel: 'Jetzt starten' };
  if (s.phase === 'schreiben' && open.length) return { title: 'Schon starten?', message: `Noch nicht fertig: ${open.join(', ')}. Was gespeichert ist, kommt vor, der Rest fehlt.`, confirmLabel: 'Trotzdem starten' };
  return null;
}

/** Was im Menü steht, passend zum Moment. */
function actions(s) {
  const own = s.phase === 'strafe' && s.victim.me;
  const skip = { frage: 'Frage überspringen', wette: 'Frage überspringen', schlagzeile: 'Foto überspringen', strafe: !own && s.victim?.choice && 'Strafe überspringen' }[s.phase];
  const early = ['lobby', 'erklaerung', 'teams', 'schreiben'].includes(s.phase);
  return [
    !s.paused && !['lobby', 'ende'].includes(s.phase) && ['pause', 'Pause'],
    !s.paused && ['frage', 'wette'].includes(s.phase) && ['zeit', '10 Sekunden mehr Zeit'],
    !s.paused && skip && ['ueberspringen', skip],
    s.admin.deal && ['trinken', 'Jemanden trinken lassen'],
    !early && ['spickzettel', 'Spickzettel zeigen'],
    s.admin.players.length && ['abgeben', 'Admin-Handy abgeben'],
  ].filter(Boolean);
}

/** Leiste über den Emojis. Zurück kommt show(stand, versteckt, beschäftigt): Wer selbst etwas zu tun hat, sieht nur das Menü und drückt nicht daneben. */
export function adminBar(el, send) {
  let state = null;
  let shown = '';
  let was = null;
  let locked = null;
  render(el, html`<div class="wrap admin-row"><button type="button" class="btn" data-remote>Admin-Menü</button><button type="button" class="btn btn--primary" data-forward></button></div>`);
  const btn = $('[data-forward]', el);
  const lock = () => {
    btn.disabled = true;
    clearTimeout(locked);
    locked = setTimeout(() => { btn.disabled = false; }, LOCK_MS);
  };
  const tell = (step, tun, more = {}) => send(null, () => api.post('/mit/api/admin', { step, tun, ...more }));

  btn.addEventListener('click', async () => {
    const { step, paused } = state;
    const question = ask(state);
    if (question && !await confirmDialog(question)) return;
    btn.disabled = true;
    await tell(step, 'weiter', { paused: Boolean(paused) });
    lock();
  });

  const choose = (title, text, use) => {
    const { players } = state.admin;
    const modal = openModal({
      title, size: 'small',
      body: html`<div class="stack"><p class="body-copy">${text}</p><div class="seats">${players.map((p) => html`<button type="button" class="btn" data-to="${p.id}">${chip(p)}</button>`)}</div></div>`,
    });
    modal.el.addEventListener('click', async (e) => {
      const to = Number(e.target.closest('[data-to]')?.dataset.to);
      if (!to) return;
      modal.close();
      // Inzwischen kann es weitergegangen sein, gemeint ist trotzdem jetzt.
      if (await use(to)) toast('Erledigt.');
    });
  };

  const cheat = async () => {
    let sheet = null;
    if (!await send(null, async () => { sheet = await api.get('/mit/api/spickzettel'); })) return;
    const { next, left, victims } = sheet;
    const kind = next && [next.poll && 'Abstimmung', next.estimate && 'Schätzfrage', next.photo && 'mit Foto'].filter(Boolean).join(', ');
    openModal({
      title: 'Spickzettel', size: 'small',
      body: html`<div class="stack">${victims.length ? html`<p class="body-copy">Noch eine Strafe vor sich: <strong>${victims.join(', ')}</strong></p>` : ''}
        ${next ? html`<div class="stack stack--tight"><p class="meta-label">Nächste Frage, ${next.category}</p><p class="dare-text">${next.title}</p><p class="body-copy">Von ${next.author}${kind ? `, ${kind}` : ''}</p></div>
          <p class="hint">${left === 1 ? 'Das ist die letzte Frage.' : `Mit dieser kommen noch ${left} Fragen.`} Fotos zu Schlagzeilen und Überraschungen bleiben geheim.</p>` : html`<p class="body-copy">Es kommt keine Frage mehr.</p>`}</div>`,
    });
  };

  const run = {
    pause: () => tell(state.step, 'pause'),
    zeit: () => tell(state.step, 'zeit'),
    trinken: () => choose('Wer soll trinken?', 'Das geht einmal je Kategorie. Es steht gleich groß auf dem Bildschirm. Wer ohne Alkohol spielt, bekommt eine kleine Aufgabe.', (to) => tell(state.step, 'trinken', { to })),
    spickzettel: cheat,
    abgeben: () => choose('Wer bekommt das Admin-Handy?', 'Du spielst normal weiter, nur die Knöpfe hat dann jemand anderes.', (to) => tell(state.step, 'abgeben', { to })),
  };

  $('[data-remote]', el).addEventListener('click', () => {
    const { step } = state;
    const modal = openModal({
      title: 'Admin-Menü', size: 'small',
      body: html`<ul class="list">${actions(state).map(([key, text]) => html`<li><button type="button" class="list-row" data-tun="${key}"><span class="grow list-row-title">${text}</span></button></li>`)}</ul>`,
    });
    modal.el.addEventListener('click', (e) => {
      const key = e.target.closest('[data-tun]')?.dataset.tun;
      if (!key) return;
      modal.close();
      // Überspringen meint, was beim Öffnen zu sehen war, nicht das Nächste.
      if (key === 'ueberspringen') tell(step, key); else run[key]();
    });
  });

  return (s, hidden, busy) => {
    state = s;
    el.hidden = !s.admin || hidden || s.phase === 'ende';
    if (was === false && s.admin) toast('Du hast jetzt das Admin-Handy. Mit den Knöpfen unten steuerst du das Spiel für alle.');
    was = Boolean(s.admin);
    btn.hidden = busy;
    btn.textContent = label(s);
    const now = `${s.step}|${Boolean(s.paused)}`;
    if (now !== shown) lock();
    shown = now;
  };
}
