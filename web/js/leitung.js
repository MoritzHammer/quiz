// Das Menü der Spielleitung: Pause, Einstellungen vor dem Start, Mitspieler, Spiel beenden.
import { api } from '/kit/js/api.js';
import { $, html } from '/kit/js/dom.js';
import { confirmDialog, openModal, toast } from '/kit/js/ui.js';
import { chip } from '/mit/avatar.js';
import { duration, played, rulesList, sipsText } from './regeln.js';
import { isLoud, setLoud } from './ton.js';

const sips = [1, 2, 3, 4, 5].map((n) => [n, sipsText(n)]);
const range = (n) => Array.from({ length: n }, (_, i) => [i + 1, String(i + 1)]);
const attempt = async (work) => { try { await work(); return true; } catch (err) { toast(err.message, { kind: 'error' }); return false; } };

export function openMenu(state) {
  const full = document.fullscreenElement;
  const items = [
    document.fullscreenEnabled && ['full', full ? 'Vollbild beenden' : 'Vollbild'],
    !state.paused && state.phase !== 'ende' && ['pause', 'Pause'],
    state.phase === 'lobby' && ['rules', 'Einstellungen'],
    ['sound', isLoud() ? 'Ton aus' : 'Ton an'],
    state.phase === 'lobby' && ['link', 'Link zum Mitspielen verschicken'],
    ['explain', 'Regeln'],
    ['players', 'Mitspieler'],
    !state.paused && ['trial', 'Countdown zu Mitternacht ausprobieren'],
    ['cards', 'Karten bearbeiten'],
  ].filter(Boolean);
  const modal = openModal({
    title: 'Menü', size: 'small',
    body: html`<ul class="list">${items.map(([key, label]) => html`<li><button type="button" class="list-row" data-do="${key}"><span class="grow list-row-title">${label}</span></button></li>`)}</ul>
      <div class="form-actions"><button type="button" class="btn btn--danger" data-do="end">Spiel beenden</button></div>`,
  });
  const actions = {
    full: () => attempt(() => (full ? document.exitFullscreen() : document.documentElement.requestFullscreen())),
    pause: () => attempt(() => api.post('/api/spiel/pause', { on: true })),
    trial: () => attempt(() => api.post('/api/spiel/pause', { on: true, trial: true })),
    rules: () => openRules(state),
    sound: () => setLoud(!isLoud()),
    link: () => shareLink(state),
    explain: () => openModal({ title: 'So geht es', body: rulesList(state.rules) }),
    players: () => openPlayers(state),
    cards: () => { location.hash = '#/karten'; },
    end: async () => {
      if (await confirmDialog({ title: 'Spiel beenden?', message: 'Punkte, Fragen und Strafen dieses Spiels sind dann weg.', confirmLabel: 'Spiel beenden', danger: true })) await attempt(() => api.del('/api/spiel'));
    },
  };
  modal.el.addEventListener('click', (e) => {
    const key = e.target.closest('[data-do]')?.dataset.do;
    if (!key) return;
    modal.close();
    actions[key]();
  });
}

async function shareLink({ link, code, rules }) {
  const url = `${link}#${code}`;
  const text = rules.early ? 'Schreib schon mal deine Fragen für unser Silvesterquiz.' : 'Spiel mit beim Silvesterquiz.';
  try {
    if (navigator.share) { await navigator.share({ text, url }); return; }
    await navigator.clipboard.writeText(url);
    toast('Link kopiert.');
  } catch (err) {
    // Abgebrochen ist kein Fehler. Ohne https darf der Browser nicht kopieren.
    if (err.name !== 'AbortError') openModal({ title: 'Link zum Mitspielen', size: 'small', body: html`<p class="body-copy">${url}</p>` });
  }
}

const switches = [
  ['early', 'Fragen schon vor dem Abend schreiben: Wer den Link öffnet, legt gleich los'],
  ['vote', 'Die Gruppe urteilt, ob eine Strafe geschafft ist'],
  ['joker', 'Joker: Jeder darf einmal seine Strafe weitergeben'],
  ['finale', 'Die letzte Frage zählt doppelt'],
  ['prizes', 'Preise vor der Siegerehrung'],
  ['midnight', 'Countdown an Silvester, drei Minuten vor Mitternacht'],
];

function openRules(state) {
  const { rules, max_rounds: max, players } = state;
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
      ${switches.map(([key, label]) => html`<label class="checkbox-row"><input type="checkbox" id="rule-${key}" ${rules[key] ? html`checked` : ''}><span>${label}</span></label>`)}
      ${players.length > 1 ? html`<p class="hint">Bisher mit ${players.length} Leuten: ${played(state)} Fragen, grob geschätzt ${duration(state)}.</p>` : ''}
      <div class="form-actions"><button class="btn btn--primary">Speichern</button></div></form>`,
  });
  const el = (key) => $(`#rule-${key}`, modal.el);
  $('form', modal.el).addEventListener('submit', async (e) => {
    e.preventDefault();
    const body = Object.fromEntries([...fields.map(([key]) => [key, Number(el(key).value)]), ...switches.map(([key]) => [key, el(key).checked])]);
    if (await attempt(() => api.put('/api/spiel/regeln', body))) modal.close();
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
    const done = await attempt(() => (kick ? api.del(`/api/spiel/spieler/${player.id}`) : api.post(`/api/spiel/spieler/${player.id}/frei`)));
    if (!done) return;
    modal.close();
    if (free) toast(`Der Platz von ${player.name} ist frei. Einfach den QR-Code scannen.`);
  });
}
