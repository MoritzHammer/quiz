// Das Menü der Spielleitung: Pause, Einstellungen vor dem Start, Mitspieler, Spiel beenden.
import { api } from '/kit/js/api.js';
import { $, html, render } from '/kit/js/dom.js';
import { confirmDialog, openModal, toast } from '/kit/js/ui.js';
import { chip } from '/mit/avatar.js';
import { quizName } from '/mit/name.js';
import { here } from '/mit/platz.js';
import { sipsText } from '/mit/worte.js';
import { duration, played, rulesList } from './regeln.js';
import { openLook } from './aussehen.js';
import { openPin } from './pin.js';
import { openCountdown } from './countdown.js';
import { openSets } from './saetze.js';
import { openArchive } from './archiv.js';
import { isLoud, setLoud } from './ton.js';
import { t } from '/mit/sprache.js';

const sips = [1, 2, 3, 4, 5].map((n) => [n, sipsText(n)]);
const attempt = async (work) => { try { await work(); return true; } catch (err) { toast(err.message, { kind: 'error' }); return false; } };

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

function invitation({ name, rules }) {
  if (rules.early) return name ? t`Schreib schon mal deine Fragen für „${name}“.` : t('Schreib schon mal deine Fragen für unser Quiz.');
  return name ? t`Spiel mit bei „${name}“.` : t('Spiel mit bei unserem Quiz.');
}

function openName({ name }) {
  const modal = openModal({
    title: 'Name ändern', size: 'small', focus: '#new-name',
    body: html`<form class="stack"><div class="field"><label for="new-name">Name des Quiz</label><input class="input" id="new-name" maxlength="30" autocomplete="off" placeholder="Quiz" value="${name}"><p class="hint">Steht oben links, auch auf den Handys. Leer heißt einfach „Quiz“.</p></div>
      <div class="form-actions"><button class="btn btn--primary">Speichern</button></div></form>`,
  });
  $('form', modal.el).addEventListener('submit', async (e) => {
    e.preventDefault();
    if (await attempt(() => api.put(here('/api/spiel/name'), { name: $('#new-name', modal.el).value }))) modal.close();
  });
}

export async function share(url, text) {
  try {
    if (navigator.share) { await navigator.share({ text, url }); return; }
    await navigator.clipboard.writeText(url);
    toast('Link kopiert.');
  } catch (err) {
    // Abgebrochen ist kein Fehler. Ohne https darf der Browser nicht kopieren.
    if (err.name !== 'AbortError') openModal({ title: 'Link', size: 'small', body: html`<p class="body-copy"><a href="${url}">${url}</a></p>` });
  }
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

const switches = [
  ['dry', 'Ohne Trinken: Alle bekommen kleine Aufgaben statt Schlucken'],
  ['early', 'Fragen schon vor dem Abend schreiben: Wer den Link öffnet, legt gleich los'],
  ['vote', 'Die Gruppe urteilt, ob eine Strafe geschafft ist'],
  ['joker', 'Joker: Jeder darf einmal seine Strafe weitergeben'],
  ['finale', 'Die letzte Frage zählt doppelt'],
  ['prizes', 'Preise vor der Siegerehrung'],
  ['estimates', 'Schätzfragen erlauben: Wer am weitesten daneben liegt, trinkt'],
  ['polls', 'Abstimmungen erlauben: Wer die meisten Stimmen bekommt, trinkt und kassiert Punkte'],
  ['headlines', 'Schlagzeilen: Jeder lädt ein Foto zu einer Überschrift hoch, zwischen den Fragen wird abgestimmt'],
  ['duels', 'Überraschung: Duell im Schnelltippen'],
  ['events', 'Überraschung: alle trinken, neue Regel oder doppelte Strafe'],
  ['partners', 'Trinkpartner: Zwei Ausgeloste trinken bis zur nächsten Kategorie zusammen'],
  ['reactions', 'Emojis vom Handy fliegen über den großen Bildschirm'],
  ['proofs', 'Beweisfotos bei Pflicht, am Ende eine Diashow'],
  ['admin_moves', 'Admin-Handy: wandert nach jeder Kategorie zum Nächsten'],
];

/** Kategorien des offenen Spiels und Karten, die seitdem dazugekommen sind. Gelöschte Karten fallen weg, wenn sie niemand braucht. */
async function selectable({ categories: current, occasion, lang }) {
  const { categories, occasions } = await api.get(`/api/auswahl?lang=${lang}`);
  const cards = [...categories, ...occasions.find((o) => o.key === occasion)?.own ?? []];
  const has = (all, { title }) => all.some((c) => c.title === title);
  return [...current.filter((c) => c.chosen || c.written || has(cards, c)), ...cards.filter((c) => !has(current, c)).map((c) => ({ ...c, chosen: false }))];
}

/** Welche Kategorien drankommen. Ausgewählte stehen oben, der Rest ist eingeklappt. save(titel) speichert. */
export function pickCategories(all, label, save) {
  const row = (c) => html`<label class="checkbox-row"><input type="checkbox" value="${c.title}" ${c.chosen || c.written ? html`checked` : ''} ${c.written ? html`disabled` : ''}>
    <span>${c.title}${c.written ? html` <span class="meta-label">${c.written === 1 ? '1 Frage' : `${c.written} Fragen`} schon geschrieben</span>` : ''}</span></label>`;
  const [on, off] = [all.filter((c) => c.chosen || c.written), all.filter((c) => !c.chosen && !c.written)];
  const modal = openModal({
    title: 'Kategorien aussuchen', size: 'small',
    body: html`<form class="stack"><p class="body-copy">Zu diesen Kategorien denken sich alle Fragen aus. Eigene legst du unter „Karten“ an.</p>
      <div>${on.map(row)}</div>${off.length ? html`<details ${on.length ? '' : html`open`}><summary class="btn">Mehr Kategorien (${off.length})</summary><div>${off.map(row)}</div></details>` : ''}
      <div class="form-actions"><button class="btn btn--primary" data-save></button></div></form>`,
  });
  const picked = () => [...modal.el.querySelectorAll('input:checked')].map((i) => i.value);
  const button = $('[data-save]', modal.el);
  const sync = () => { const n = picked().length; button.disabled = !n; button.textContent = n ? `${label} (${n})` : 'Keine ausgewählt'; };
  sync();
  $('form', modal.el).addEventListener('change', sync);
  $('form', modal.el).addEventListener('submit', async (e) => {
    e.preventDefault();
    button.disabled = true;
    if (await attempt(() => save(picked()))) modal.close(); else button.disabled = false;
  });
}

function openRules(state) {
  const { rules, players } = state;
  const fields = [
    ['seconds', 'Timer je Frage', [10, 15, 20, 30, 45, 60].map((n) => [n, `${n} Sekunden`])],
    ['per_player', 'Fragen, die jeder schreibt', [...(state.stock.length ? [[0, 'Keine, nur die gespeicherten']] : []), ...[1, 2, 3, 4, 5].map((n) => [n, String(n)])]],
    ['questions', 'Fragen, die gespielt werden', [[0, 'Alle'], ...[10, 15, 20, 30, 40, 60].map((n) => [n, `Höchstens ${n}, von jedem gleich viele`])]],
    ['losers', 'Wahrheit oder Pflicht je Frage', [[0, 'Niemand'], ...[1, 2, 3, 4, 5].map((n) => [n, n === 1 ? '1 Person, die falsch lag' : `${n} Personen, die falsch lagen`]), [20, 'Alle, die falsch lagen']]],
    ['rest_sips', 'Alle anderen, die falsch lagen, trinken', [[0, 'Nichts'], ...sips]],
    ['sips', 'Wer Wahrheit und Pflicht nicht will, trinkt', sips],
    ['bets', 'Wetten: Punkte auf die nächste Frage setzen', [[0, 'Nie'], [1, 'Einmal je Kategorie'], [2, 'Vor jeder Frage']]],
    ['teams', 'Teams', [[0, 'Keine, jeder für sich'], ...[2, 3, 4].map((n) => [n, `${n} Teams, das schwächste trinkt nach jeder Kategorie`])]],
    ['surprises', 'Überraschungen zwischendurch', [[0, 'Keine'], [3, 'Oft, etwa alle 3 Fragen'], [5, 'Manchmal, etwa alle 5 Fragen'], [8, 'Selten, etwa alle 8 Fragen']]],
  ];
  const modal = openModal({
    title: 'Einstellungen', size: 'small', focus: '#rule-seconds',
    body: html`<form class="stack">${fields.map(([key, label, options]) => html`<div class="field"><label for="rule-${key}">${label}</label>
      <select class="select" id="rule-${key}">${options.map(([value, text]) => html`<option value="${value}" ${value === rules[key] ? html`selected` : ''}>${text}</option>`)}</select></div>`)}
      ${switches.map(([key, label]) => html`<label class="checkbox-row"><input type="checkbox" id="rule-${key}" ${rules[key] ? html`checked` : ''}><span>${label}</span></label>`)}
      ${players.length > 1 ? html`<p class="hint">Bisher mit ${players.length} Leuten: ${played(state)} Fragen, grob geschätzt ${duration(state)}.</p>` : ''}
      <div class="form-actions"><button class="btn btn--primary">Speichern</button></div></form>`,
  });
  const el = (key) => $(`#rule-${key}`, modal.el);
  $('form', modal.el).addEventListener('submit', async (e) => {
    e.preventDefault();
    const body = Object.fromEntries([['rounds', rules.rounds], ['midnight', rules.midnight], ...fields.map(([key]) => [key, Number(el(key).value)]), ...switches.map(([key]) => [key, el(key).checked])]);
    if (await attempt(() => api.put(here('/api/spiel/regeln'), body))) modal.close();
  });
}

/** Ein Mitspieler darf am eigenen Handy weiterschalten, der Bildschirm kann es trotzdem noch. */
function openAdmin({ players, admin }) {
  const modal = openModal({
    title: 'Admin-Handy', size: 'small', focus: '#admin',
    body: html`<form class="stack"><div class="field"><label for="admin">Wer steuert das Spiel am Handy?</label>
        <select class="select" id="admin"><option value="">Niemand</option>${players.map((p) => html`<option value="${p.id}">${p.name}</option>`)}</select>
        <p class="hint">Diese Person spielt normal mit und kann zusätzlich weiterschalten, Pause machen, mehr Zeit geben, etwas überspringen und einmal je Kategorie jemanden trinken lassen. Hier am Bildschirm geht es weiterhin auch. Gilt sofort, auch im laufenden Spiel.</p></div>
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

function openPlayers({ players }) {
  const modal = openModal({
    title: 'Mitspieler', size: 'small',
    body: players.length ? html`<p class="body-copy">Akku leer? „Handy tauschen“ macht den Platz frei. Mit einem anderen Handy den QR-Code scannen und auf den eigenen Namen tippen, die Punkte bleiben.</p>
      <ul class="list">${players.map((p) => html`<li class="list-row"><span class="grow">${chip(p)}</span>${p.online ? html`<button type="button" class="btn" data-free="${p.id}" aria-label="Handy von ${p.name} tauschen">Handy tauschen</button>` : html`<span class="badge">Nicht verbunden</span>`}<button type="button" class="btn" data-kick="${p.id}" aria-label="${p.name} entfernen">Entfernen</button></li>`)}</ul>` : html`<p class="body-copy">Noch ist niemand dabei.</p>`,
  });
  modal.el.addEventListener('click', async (e) => {
    const { free, kick } = e.target.closest('[data-kick], [data-free]')?.dataset ?? {};
    const player = players.find((p) => p.id === Number(free ?? kick));
    if (!player) return;
    if (kick && !await confirmDialog({ title: 'Mitspieler entfernen?', message: `${player.name} verliert alle Punkte und müsste neu beitreten.`, confirmLabel: 'Entfernen', danger: true })) return;
    const done = await attempt(() => (kick ? api.del(here(`/api/spiel/spieler/${player.id}`)) : api.post(here(`/api/spiel/spieler/${player.id}/frei`))));
    if (!done) return;
    modal.close();
    if (free) toast(`Der Platz von ${player.name} ist frei. Einfach den QR-Code scannen.`);
  });
}
