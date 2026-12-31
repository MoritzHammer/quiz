// Das Menü der Spielleitung: Pause, Einstellungen vor dem Start, Mitspieler, Spiel beenden.
import { api } from '/kit/js/api.js';
import { $, html, render } from '/kit/js/dom.js';
import { confirmDialog, openModal, toast } from '/kit/js/ui.js';
import { quizName } from '/mit/name.js';
import { here } from '/mit/platz.js';
import { openPin } from '/mit/aushang.js';
import { openLook } from '/mit/aussehen.js';
import { openCountdown } from '/mit/countdown.js';
import { rulesList } from '/mit/regeln.js';
import { attempt, invitation, openName, openPlayers, openRules, pickCategories, share } from '/mit/steuern.js';
import { openSets } from './saetze.js';
import { openArchive } from './archiv.js';
import { isLoud, setLoud } from './ton.js';

export function openMenu(current) {
  const state = current();
  const full = document.fullscreenElement;
  const items = [
    document.fullscreenEnabled && ['full', full ? 'Vollbild beenden' : 'Vollbild'],
    !state.paused && state.phase !== 'ende' && ['pause', 'Pause'],
    state.phase !== 'ende' && ['name', 'Name ändern'],
    state.phase !== 'ende' && ['pin', 'Mit PIN beitreten lassen'],
    state.phase !== 'ende' && ['look', 'Farbe und Logo'],
    state.phase === 'lobby' && ['categories', 'Kategorien aussuchen'],
    state.phase === 'lobby' && ['rules', 'Einstellungen'],
    ['sound', isLoud() ? 'Ton aus' : 'Ton an'],
    state.phase === 'lobby' && ['link', 'Link zum Mitspielen verschicken'],
    ['explain', 'Regeln'],
    ['players', 'Mitspieler'],
    state.players.length && ['admin', 'Admin-Handy festlegen'],
    !state.paused && state.rules.midnight && state.midnight && ['trial', 'Countdown ausprobieren'],
    state.phase !== 'ende' && ['countdown', 'Countdown einstellen'],
    ['cards', 'Karten bearbeiten'],
    ['archive', 'Sichern und zurückholen'],
    ['sets', 'Gespeicherte Fragen'],
    ['all', 'Alle Quizze'],
  ].filter(Boolean);
  const modal = openModal({
    title: 'Menü', size: 'small',
    body: html`<ul class="list">${items.map(([key, label]) => html`<li><button type="button" class="list-row" data-do="${key}"><span class="grow list-row-title">${label}</span></button></li>`)}</ul>
      <div class="form-actions"><button type="button" class="btn btn--danger" data-do="end">Spiel beenden</button></div>`,
  });
  const actions = {
    full: () => attempt(() => (full ? document.exitFullscreen() : document.documentElement.requestFullscreen())),
    pause: () => attempt(() => api.post(here('/api/spiel/pause'), { on: true })),
    trial: () => attempt(() => api.post(here('/api/spiel/pause'), { on: true, trial: true })),
    name: () => openName(state),
    pin: () => openPin(state, attempt),
    look: () => openLook(state, attempt),
    sets: () => attempt(() => openSets(current, attempt)),
    countdown: () => openCountdown(state, attempt),
    rules: () => openRules(state),
    categories: () => attempt(async () => pickCategories(await selectable(state), 'Speichern', (titles) => api.put(here('/api/spiel/kategorien'), { categories: titles }))),
    sound: () => setLoud(!isLoud()),
    link: () => share(`${state.link}#${state.code}`, invitation(state)),
    explain: () => openModal({ title: 'So geht es', body: rulesList(state.rules) }),
    players: () => openPlayers(state),
    admin: () => openAdmin(state),
    archive: () => openArchive(state, (code) => { location.hash = `#/?code=${encodeURIComponent(code)}`; }),
    cards: () => { location.hash = '#/karten'; },
    all: () => { location.hash = '#/?alle=1'; },
    end: async () => {
      if (await confirmDialog({ title: 'Spiel beenden?', message: 'Das Quiz kommt mit Spielstand, Fragen und Fotos ins Archiv. Von der Startseite aus kannst du es wieder zurückholen.', confirmLabel: 'Spiel beenden', danger: true }) && await attempt(() => api.del(here('/api/spiel')))) toast('Beendet. Das Quiz liegt im Archiv.');
    },
  };
  modal.el.addEventListener('click', (e) => {
    const key = e.target.closest('[data-do]')?.dataset.do;
    if (!key) return;
    modal.close();
    actions[key]();
  });
}

/** Rückblicke auf frühere Spiele, zum Ansehen und Löschen. */
export async function recapList(host, signal) {
  const recaps = await api.get('/api/rueckblicke', { signal }).catch(() => []);
  if (!recaps.length || !host.isConnected) return;
  const day = (at) => new Date(at).toLocaleDateString('de-DE', { day: 'numeric', month: 'long', year: 'numeric' });
  render(host, html`<section class="start stack stack--tight"><h2 class="panel-title">Rückblicke</h2><ul class="list">${recaps.map((r) => html`<li class="list-row">
    <a class="grow list-row-title recap-link" href="/mit/rueckblick.html#${r.token}">${quizName(r.name ?? 'Silvesterquiz')}, ${day(r.created_at)}, ${r.players} Leute</a><button type="button" class="btn" data-drop="${r.token}" aria-label="Rückblick vom ${day(r.created_at)} löschen">Löschen</button></li>`)}</ul></section>`);
  host.addEventListener('click', async (e) => {
    const token = e.target.closest('[data-drop]')?.dataset.drop;
    if (!token || !await confirmDialog({ title: 'Rückblick löschen?', message: 'Der geteilte Link funktioniert dann nicht mehr.', confirmLabel: 'Löschen', danger: true })) return;
    if (await attempt(() => api.del(`/api/rueckblicke/${token}`))) { render(host, html``); recapList(host, signal); }
  }, { once: true });
}

/** Kategorien des offenen Spiels und Karten, die seitdem dazugekommen sind. Gelöschte Karten fallen weg, wenn sie niemand braucht. */
async function selectable({ categories: current, occasion, lang }) {
  const { categories, occasions } = await api.get(`/api/auswahl?lang=${lang}`);
  const cards = [...categories, ...occasions.find((o) => o.key === occasion)?.own ?? []];
  const has = (all, { title }) => all.some((c) => c.title === title);
  return [...current.filter((c) => c.chosen || c.written || has(cards, c)), ...cards.filter((c) => !has(current, c)).map((c) => ({ ...c, chosen: false }))];
}

/** Ein Mitspieler darf am eigenen Handy weiterschalten, der Bildschirm kann es trotzdem noch. */
function openAdmin({ players, admin }) {
  const modal = openModal({
    title: 'Admin-Handy', size: 'small', focus: '#admin',
    body: html`<form class="stack"><div class="field"><label for="admin">Wer steuert das Spiel am Handy?</label>
        <select class="select" id="admin"><option value="">Niemand</option>${players.map((p) => html`<option value="${p.id}">${p.name}</option>`)}</select>
        <p class="hint">Diese Person spielt normal mit und kann zusätzlich weiterschalten, Pause machen, zurückgehen, etwas überspringen, Leute entfernen und das Spiel beenden. Hier am Bildschirm geht es weiterhin auch. Gilt sofort, auch im laufenden Spiel.</p></div>
      <div class="form-actions"><button class="btn btn--primary">Speichern</button></div></form>`,
  });
  const select = $('#admin', modal.el);
  select.value = String(admin ?? '');
  $('form', modal.el).addEventListener('submit', async (e) => {
    e.preventDefault();
    const id = select.value ? Number(select.value) : null;
    if (!await attempt(() => api.put(here('/api/spiel/admin'), { id }))) return;
    modal.close();
    toast(id ? `${players.find((p) => p.id === id).name} hat jetzt das Admin-Handy.` : 'Niemand hat mehr das Admin-Handy.');
  });
}
