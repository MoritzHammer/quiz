// Der große Bildschirm. Der Server gibt den Stand vor, hier wird er gezeichnet und weitergeschaltet.
import { api } from '/kit/js/api.js';
import { $, html, render } from '/kit/js/dom.js';
import { banner } from '/kit/js/shell.js';
import { confirmDialog, openModal, toast } from '/kit/js/ui.js';
import { chip, picture, shape } from '/mit/avatar.js';
import { countdown, live, painter } from '/mit/live.js';
import { openManage, openRules } from './leitung.js';
import { finale, table } from './rangliste.js';
import { duration, played, rulesList, sipsText } from './regeln.js';

const penaltyName = { wahrheit: 'Wahrheit', pflicht: 'Pflicht', trinken: 'Trinken' };
const byId = (s, id) => s.players.find((p) => p.id === id);
const faces = (s, ids) => ids.map((id) => byId(s, id)).filter(Boolean).map((p) => chip(p));
const crumb = (s) => html`<p class="stage-crumb">${s.category.title}, Frage ${s.index + 1} von ${s.count}</p>`;

/** Je Phase: page (einmal je Schritt), parts (was sich darin ändert), next (Text des Hauptknopfs), after (nach dem Zeichnen). */
const phases = {
  lobby: (s) => ({
    page: () => html`<div class="lobby">
        <div class="stack lobby-join"><img class="qr" src="/api/spiel/qr.svg" alt="QR-Code zum Mitspielen" width="400" height="400">
          <p class="body-copy">Oder öffne <strong>${s.link.replace(/^https?:\/\//, '')}</strong> und gib den Code ein:</p><p class="stage-code">${s.code}</p></div>
        <div class="stack grow"><h1 class="stage-title">Scannen und mitspielen</h1><div data-part="hint"></div><div data-part="players"></div><p class="hint" data-part="rules"></p></div>
      </div>`,
    parts: {
      hint: /\/\/(localhost|127\.)/.test(s.link) ? html`<div class="alert-box"><strong>Handys erreichen diese Adresse nicht</strong><span>Starte das Spiel mit PUBLIC_URL, siehe README.</span></div>` : html``,
      players: s.players.length ? html`<p class="meta-label">${s.players.length} von 20 dabei</p><div class="people">${s.players.map((p) => chip(p))}</div>` : html`<p class="body-copy">Noch ist niemand da.</p>`,
      rules: html`Jeder schreibt ${s.rules.per_player === 1 ? 'eine Frage' : `${s.rules.per_player} Fragen`}, ${s.rules.seconds} Sekunden zum Tippen.${s.players.length > 1 ? html` Mit ${s.players.length} Leuten sind das ${played(s)} Fragen, grob geschätzt ${duration(s)}.` : ''}`,
    },
    next: 'Spiel starten', disabled: s.players.length < 2,
  }),
  erklaerung: (s) => ({
    page: () => html`<h1 class="stage-title">So geht es</h1>${rulesList(s.rules, true)}`,
    next: 'Weiter',
  }),
  schreiben: (s) => {
    const open = s.players.filter((p) => !p.ready);
    return {
      page: () => html`<h1 class="stage-title">Denkt euch was aus</h1><p class="stage-text">Am Handy: ${s.rules.per_player === 1 ? 'eine Frage' : `${Math.min(s.rules.per_player, s.rules.rounds)} Fragen`} mit vier Antworten, eine Wahrheit und eine Pflicht.</p><div data-part="players"></div>`,
      parts: { players: html`<p class="meta-label">${s.players.length - open.length} von ${s.players.length} sind fertig</p><div class="people">${s.players.map((p) => chip(p, html`<span class="badge ${p.ready ? 'badge--done' : ''}">${p.ready ? 'Fertig' : 'Schreibt'}</span>`))}</div>` },
      next: 'Spielphase starten',
      ask: open.length ? { title: 'Schon starten?', message: `Noch nicht fertig: ${open.map((p) => p.name).join(', ')}. Was gespeichert ist, kommt vor, der Rest fehlt.`, confirmLabel: 'Trotzdem starten' } : null,
    };
  },
  kategorie: (s) => ({
    page: () => html`<div class="stage-middle"><p class="stage-crumb">Kategorie ${s.round} von ${s.rounds}</p><h1 class="stage-huge">${s.category.title}</h1><p class="stage-text">${s.category.questions === 1 ? 'Eine Frage' : `${s.category.questions} Fragen`} von euch</p></div>`,
    next: 'Los geht es',
  }),
  frage: (s) => ({
    page: () => html`${crumb(s)}<h1 class="stage-question">${s.question.title}</h1>
      <div class="timer" data-timer><span class="stage-seconds" data-seconds></span><div class="timer-bar"><span></span></div><span class="stage-text" data-part="answered"></span></div>
      <div class="stage-options" data-options hidden>${s.question.options.map((o, i) => html`<div class="option option--${i}">${shape(i)}<span>${o}</span></div>`)}</div>`,
    parts: { answered: html`${s.answered} von ${s.guessers} getippt` },
    next: 'Auflösen', quiet: true,
    after: (root) => countdown($('[data-timer]', root), s, () => { $('[data-options]', root).hidden = false; }),
  }),
  ergebnis: (s) => {
    const silent = s.wrong.filter((id) => !s.question.votes.flat().includes(id));
    return {
      page: () => html`${crumb(s)}<h1 class="stage-question">${s.question.title}</h1>
        <div class="stage-options">${s.question.options.map((o, i) => html`<div class="result ${i === s.question.correct ? 'is-correct' : ''}">
          <div class="option option--${i}">${shape(i)}<span class="grow">${o}</span>${i === s.question.correct ? html`<span class="badge badge--done">Richtig</span>` : ''}</div><div class="people">${faces(s, s.question.votes[i])}</div></div>`)}</div>
        ${silent.length ? html`<div class="row"><span class="meta-label">Nicht getippt:</span>${faces(s, silent)}</div>` : ''}
        <div class="verdicts">
          <div class="stack stack--tight"><h2 class="panel-title">${s.winner ? 'Am schnellsten richtig' : 'Niemand wusste es'}</h2>${s.winner ? chip(byId(s, s.winner.id) ?? { name: s.winner.name, avatar: 0 }, html`<span class="badge badge--done">+${s.winner.gained}</span>`) : ''}<p class="meta-label">Frage von ${s.question.author}</p></div>
          <div class="stack stack--tight">${s.victims.length ? html`<h2 class="panel-title">Wahrheit oder Pflicht, der Reihe nach</h2><ol class="people">${s.victims.map((id, i) => html`<li class="row"><span class="big-number">${i + 1}</span>${faces(s, [id])}</li>`)}</ol>` : ''}
            ${s.drinkers.length ? html`<h2 class="panel-title">${s.drinkers.length === 1 ? 'Trinkt' : 'Trinken'} ${sipsText(s.rules.rest_sips)}</h2><div class="people">${faces(s, s.drinkers)}</div>` : ''}
            ${s.victims.length + s.drinkers.length ? '' : html`<h2 class="panel-title">Alle verschont</h2>`}</div>
        </div>`,
      next: s.victims.length ? 'Zu den Strafen' : 'Weiter',
    };
  },
  strafe: (s) => {
    const { choice } = s.victim;
    const later = s.victims.slice(1);
    return {
      page: () => html`<div class="stage-middle"><span class="stage-face">${picture(byId(s, s.victim.id))}</span><h1 class="stage-title">${s.victim.name} ist dran</h1><div class="stage-dare" data-part="dare"></div>
        ${later.length ? html`<div class="row"><span class="meta-label">Danach:</span>${faces(s, later)}</div>` : ''}</div>`,
      parts: {
        dare: choice ? html`<p class="stage-choice stage-choice--${choice.kind}">${penaltyName[choice.kind]}</p><p class="stage-dare-text">${choice.kind === 'trinken' ? `${sipsText(s.rules.sips)}${s.victim.alcohol ? '' : ', ohne Alkohol'}. Prost!` : choice.text}</p>`
          : html`<div class="stage-choices"><button type="button" class="option option--1" data-choose="wahrheit">Wahrheit</button><button type="button" class="option option--0" data-choose="pflicht">Pflicht</button><button type="button" class="option option--2" data-choose="trinken">${sipsText(s.rules.sips)} trinken</button></div>`,
      },
      next: choice ? 'Erledigt' : 'Überspringen', quiet: !choice,
    };
  },
  rangliste: (s) => ({
    page: () => html`<p class="stage-crumb">Nach ${s.round} von ${s.rounds} Kategorien</p><h1 class="stage-title">Rangliste</h1>${s.water ? html`<div class="alert-box alert-box--info"><strong>Wasserrunde</strong><span>Alle trinken ein Glas Wasser, dann geht es weiter.</span></div>` : ''}${table(s.players)}`,
    next: s.last ? 'Zur Siegerehrung' : 'Nächste Kategorie',
  }),
  ende: (s) => ({
    page: () => html`<h1 class="stage-title">Siegerehrung</h1><div data-finale></div>`,
    after: (root) => finale($('[data-finale]', root), s.players),
    next: null,
  }),
};

async function lobbyless({ root, signal }, onStart) {
  const { game } = await api.get('/api/spiel', { signal });
  if (game) return true;
  render(root, html`<div class="state-box start"><h1 class="section-title">Neues Spiel</h1>
    <p class="body-copy">Alle scannen den QR-Code, denken sich Fragen und Strafen aus, und dann wird getippt. Wer falsch liegt, bekommt Wahrheit oder Pflicht, oder trinkt.</p>
    <button type="button" class="btn btn--primary" data-open>Spiel eröffnen</button></div>`);
  $('[data-open]', root).addEventListener('click', async (e) => {
    e.target.disabled = true;
    try { await api.post('/api/spiel'); onStart(); } catch (err) { e.target.disabled = false; toast(err.message, { kind: 'error' }); }
  });
  return false;
}

export async function gameView(ctx) {
  const { root, signal } = ctx;
  const begin = () => { if (!signal.aborted) stage(ctx, () => gameView(ctx)); };
  if (await lobbyless(ctx, begin)) begin();
  else root.classList.remove('stage');
}

function stage({ root, signal }, onGone) {
  const stop = new AbortController();
  signal.addEventListener('abort', () => stop.abort());
  let state = null;
  render(root, html`<div class="stage"><div class="stage-body" data-body></div><div class="stage-bar">
    <div class="row"><button type="button" class="btn" data-full>Vollbild</button><button type="button" class="btn" data-rules>Einstellungen</button><button type="button" class="btn" data-explain>Regeln</button><button type="button" class="btn" data-manage>Verwalten</button></div>
    <button type="button" class="btn btn--primary stage-next" data-next></button></div></div>`);
  const [body, next, full, rules] = ['[data-body]', '[data-next]', '[data-full]', '[data-rules]'].map((sel) => $(sel, root));
  const paint = painter(body);
  full.hidden = !document.fullscreenEnabled;
  const syncFull = () => { full.textContent = document.fullscreenElement ? 'Vollbild beenden' : 'Vollbild'; };
  document.addEventListener('fullscreenchange', syncFull, { signal: stop.signal });
  syncFull();

  const show = (s) => {
    state = s;
    const { page, parts, next: label, disabled = false, quiet = false, after } = phases[s.phase](s);
    if (paint(String(s.step), page, parts)) { after?.(body); scrollTo(0, 0); }
    next.hidden = !label;
    next.textContent = label ?? '';
    next.disabled = disabled;
    next.classList.toggle('btn--primary', !quiet);
    rules.hidden = s.phase !== 'lobby';
  };
  const send = async (work) => { try { await work(); } catch (err) { toast(err.message, { kind: 'error' }); } };

  root.addEventListener('click', (e) => {
    const btn = e.target.closest('button');
    if (!btn || !state) return;
    const { step } = state;
    if (btn === next) {
      // Die Erklärung kommt Punkt für Punkt, damit man sie vorlesen kann.
      const hidden = $('.rule[hidden]', body);
      if (hidden) { hidden.hidden = false; return; }
      const { ask } = phases[state.phase](state);
      send(async () => { if (!ask || await confirmDialog(ask)) await api.post('/api/spiel/weiter', { step }); });
    }
    if (btn.dataset.choose) send(() => api.post('/api/spiel/strafe', { step, kind: btn.dataset.choose }));
    if (btn === full) send(() => (document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen()));
    if (btn === rules) openRules(state);
    if (btn.matches('[data-manage]')) openManage(state);
    if (btn.matches('[data-explain]')) openModal({ title: 'So geht es', body: rulesList(state.rules) });
  }, { signal: stop.signal });

  live('/api/spiel/live', {
    signal: stop.signal, onState: show,
    onLost: (on) => { if (on) banner('banner-spiel', html`<span>Verbindung zum Server weg. Ich versuche es weiter.</span>`); else $('#banner-spiel')?.remove(); },
    onGone: () => { stop.abort(); if (!signal.aborted) onGone(); },
  });
  signal.addEventListener('abort', () => $('#banner-spiel')?.remove());
}
