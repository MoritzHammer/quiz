// Admin-Handy: Wer es hat, steuert das Spiel von seinem Platz aus, wie mit einer Fernbedienung.
import { api } from '/kit/js/api.js';
import { $, render } from '/kit/js/dom.js';
import { toast } from '/kit/js/ui.js';
import { chip } from './avatar.js';
import { serverNow } from './live.js';
import { here, host } from './platz.js';
import { confirmDialog, html, openModal, t } from './sprache.js';
import { openMore } from './leitung.js';
import { either } from './worte.js';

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
  if (s.paused) return s.paused.until > serverNow() && !s.paused.trial ? { title: t('Countdown abbrechen?'), message: t('Dann zählt das Spiel nicht noch einmal herunter.'), confirmLabel: t('Weiterspielen') } : null;
  const open = (s.writers ?? []).filter((w) => !w.ready).map((w) => w.name);
  if (s.phase === 'lobby') return { title: t('Spiel jetzt starten?'), message: t('Das gilt für alle. Danach stehen Kategorien und Einstellungen fest.'), confirmLabel: t('Jetzt starten') };
  if (s.phase === 'schreiben' && open.length) return { title: t('Schon starten?'), message: t`Noch nicht fertig: ${open.join(', ')}. Was gespeichert ist, kommt vor, der Rest fehlt.`, confirmLabel: t('Trotzdem starten') };
  return null;
}

/** Was im Menü steht, passend zum Moment. */
function actions(s, busy) {
  const skip = { frage: 'Frage überspringen', wette: 'Frage überspringen', schlagzeile: 'Foto überspringen', strafe: s.victim?.choice && 'Strafe überspringen' }[s.phase];
  const early = ['lobby', 'erklaerung', 'teams', 'schreiben'].includes(s.phase);
  // Schnelles steht vorn. Wer gerade selbst etwas zu tun hat, findet „Weiter“ nur hier.
  return [
    s.admin.back && ['zurueck', 'Einen Schritt zurück'],
    busy && s.phase !== 'ende' && ['weiter', label(s)],
    !s.paused && !['lobby', 'ende'].includes(s.phase) && ['pause', 'Pause'],
    !s.paused && ['frage', 'wette'].includes(s.phase) && ['zeit', '10 Sekunden mehr Zeit'],
    !s.paused && skip && ['ueberspringen', skip],
    !s.paused && s.phase === 'strafe' && !s.victim.choice && !s.victim.me && ['waehlen', 'Strafe für jemanden wählen'],
    s.admin.deal && ['trinken', either('Jemanden trinken lassen', 'Jemandem eine Aufgabe geben')],
    !early && s.phase !== 'ende' && ['spickzettel', 'Spickzettel zeigen'],
    s.admin.players.length && s.phase !== 'ende' && ['abgeben', 'Admin-Handy abgeben'],
    ['ton', 'Ton am Bildschirm umschalten'],
    ['mehr', 'Mitspieler, Countdown und mehr'],
  ].filter(Boolean);
}

/** Leiste über den Emojis. Heraus kommt show(stand, beschäftigt): Wer selbst etwas zu tun hat, sieht nur das Menü und drückt nicht daneben. */
export function adminBar(el, send) {
  let state = null;
  let shown = '';
  let was = null;
  let locked = null;
  let occupied = false;
  render(el, html`<div class="wrap admin-row"><button type="button" class="btn" data-remote>Admin-Menü</button><button type="button" class="btn btn--primary" data-forward></button></div>`);
  const btn = $('[data-forward]', el);
  const lock = () => {
    btn.disabled = true;
    clearTimeout(locked);
    locked = setTimeout(() => { btn.disabled = false; }, LOCK_MS);
  };
  const tell = (step, tun, more = {}) => send(null, () => api.post(here('/mit/api/admin'), { step, tun, ...more }));

  const forward = async () => {
    const { step, paused } = state;
    const question = ask(state);
    if (question && !await confirmDialog(question)) return;
    btn.disabled = true;
    await tell(step, 'weiter', { paused: Boolean(paused) });
    lock();
  };
  btn.addEventListener('click', forward);

  /** Für alle, deren Handy gerade nicht mitspielt. */
  const penalty = () => {
    const { step, victim } = state;
    if (!victim) return;
    const modal = openModal({
      title: victim.name, size: 'small',
      body: html`<div class="stack">${[['wahrheit', t('Wahrheit')], ['pflicht', t('Pflicht')], ['trinken', either('Trinken', 'Kleine Aufgabe')]].map(([kind, text]) => html`<button type="button" class="btn is-big" data-kind="${kind}">${text}</button>`)}</div>`,
    });
    modal.el.addEventListener('click', (e) => {
      const kind = e.target.closest('[data-kind]')?.dataset.kind;
      if (!kind) return;
      modal.close();
      send(null, () => api.post(host('/api/spiel/strafe'), { step, kind }));
    });
  };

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
      if (await use(to)) toast(t('Erledigt.'));
    });
  };

  const cheat = async () => {
    let sheet = null;
    if (!await send(null, async () => { sheet = await api.get(here('/mit/api/spickzettel')); })) return;
    const { next, left, victims } = sheet;
    const kind = next && [next.poll && t('Abstimmung'), next.estimate && t('Schätzfrage'), next.photo && t('mit Foto')].filter(Boolean).join(', ');
    openModal({
      title: t('Spickzettel'), size: 'small',
      body: html`<div class="stack">${victims.length ? html`<p class="body-copy">Noch eine Strafe vor sich: <strong>${victims.join(', ')}</strong></p>` : ''}
        ${next ? html`<div class="stack stack--tight"><p class="meta-label">${t`Nächste Frage, ${next.category}`}</p><p class="dare-text">${next.title}</p><p class="body-copy">${t`Von ${next.author}`}${kind ? `, ${kind}` : ''}</p></div>
          <p class="hint">${left === 1 ? t('Das ist die letzte Frage.') : t`Mit dieser kommen noch ${left} Fragen.`} Fotos zu Schlagzeilen und Überraschungen bleiben geheim.</p>` : html`<p class="body-copy">Es kommt keine Frage mehr.</p>`}</div>`,
    });
  };

  const run = {
    weiter: forward,
    waehlen: penalty,
    ton: () => tell(state.step, 'ton'),
    mehr: () => send(null, openMore),
    pause: () => tell(state.step, 'pause'),
    zeit: () => tell(state.step, 'zeit'),
    trinken: () => choose(either('Wer soll trinken?', 'Wer bekommt die Aufgabe?'), either('Das geht einmal je Kategorie. Es steht gleich groß auf dem Bildschirm. Wer ohne Alkohol spielt, bekommt eine kleine Aufgabe.', 'Das geht einmal je Kategorie. Es steht gleich groß auf dem Bildschirm.'), (to) => tell(state.step, 'trinken', { to })),
    spickzettel: cheat,
    abgeben: () => choose(t('Wer bekommt das Admin-Handy?'), t('Du spielst normal weiter, nur die Knöpfe hat dann jemand anderes.'), (to) => tell(state.step, 'abgeben', { to })),
  };

  $('[data-remote]', el).addEventListener('click', () => {
    const { step } = state;
    const modal = openModal({
      title: t('Admin-Menü'), size: 'small',
      body: html`<ul class="list">${actions(state, occupied).map(([key, text]) => html`<li><button type="button" class="list-row" data-tun="${key}"><span class="grow list-row-title">${t(text)}</span></button></li>`)}</ul>`,
    });
    modal.el.addEventListener('click', (e) => {
      const key = e.target.closest('[data-tun]')?.dataset.tun;
      if (!key) return;
      modal.close();
      // Überspringen meint, was beim Öffnen zu sehen war, nicht das Nächste.
      if (key === 'ueberspringen') tell(step, key);
      else if (key === 'zurueck') send(null, () => api.post(here('/mit/api/schritt-zurueck'), { step }));
      else run[key]();
    });
  });

  return (s, busy) => {
    state = s;
    occupied = busy;
    el.hidden = !s.admin;
    if (was === false && s.admin) toast(t('Du hast jetzt das Admin-Handy. Mit den Knöpfen unten steuerst du das Spiel für alle.'));
    was = Boolean(s.admin);
    btn.hidden = busy || s.phase === 'ende';
    btn.textContent = t(label(s));
    // Beim Laden stand die Sprache des Quiz noch nicht fest.
    $('[data-remote]', el).textContent = t('Admin-Menü');
    const now = `${s.step}|${Boolean(s.paused)}`;
    if (now !== shown) lock();
    shown = now;
  };
}
