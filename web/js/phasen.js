// Was der große Bildschirm in jeder Phase zeigt. Immer nur eine Sache, groß genug fürs andere Ende des Zimmers.
import { $, html } from '/kit/js/dom.js';
import { chip, picture, shape } from '/mit/avatar.js';
import { countdown, untilMidnight } from '/mit/live.js';
import { confetti, finale, table } from './rangliste.js';
import { rulesList, sipsText } from './regeln.js';
import { play } from './ton.js';

const penaltyName = { wahrheit: 'Wahrheit', pflicht: 'Pflicht', trinken: 'Trinken' };
const byId = (s, id) => s.players.find((p) => p.id === id);
const faces = (s, ids) => ids.map((id) => byId(s, id)).filter(Boolean).map((p) => chip(p));
const people = (s, ids) => html`<div class="people people--${ids.length > 8 ? 'many' : 'few'}">${faces(s, ids)}</div>`;
const middle = (content) => html`<div class="stage-middle">${content}</div>`;
const crumb = (s) => html`<p class="stage-crumb">${s.double ? 'Letzte Frage, zählt doppelt' : `${s.category.title}, Frage ${s.index + 1} von ${s.count}`}</p>`;

/** Je Phase: page (einmal je Schritt), parts (was sich darin ändert), next (Text des Hauptknopfs), after (nach dem Zeichnen). */
export const phases = {
  lobby: (s) => ({
    page: () => html`<div class="lobby">
        <div class="stack lobby-join"><img class="qr" src="/api/spiel/qr.svg" alt="QR-Code zum Mitspielen" width="400" height="400">
          <p class="body-copy">Oder <strong>${s.link.replace(/^https?:\/\//, '')}</strong> mit dem Code</p><p class="stage-code">${s.code}</p></div>
        <div class="stack grow"><h1 class="stage-title">Scannen und mitspielen</h1><div data-part="hint"></div><div data-part="players"></div></div>
      </div>`,
    parts: {
      hint: /\/\/(localhost|127\.)/.test(s.link) ? html`<div class="alert-box"><strong>Handys erreichen diese Adresse nicht</strong><span>Starte das Spiel mit PUBLIC_URL, siehe SETUP.md.</span></div>` : html``,
      players: s.players.length ? html`<p class="stage-text"><strong>${s.players.length} dabei${s.rules.early ? `, ${s.players.filter((p) => p.ready).length} mit dem Schreiben fertig` : ''}</strong></p>${people(s, s.players.map((p) => p.id))}` : html`<p class="stage-text">Noch ist niemand da.</p>`,
    },
    next: 'Spiel starten', disabled: s.players.length < 2,
  }),
  erklaerung: (s) => ({
    page: () => html`<h1 class="stage-crumb">So geht es</h1>${rulesList(s.rules, true)}`,
    next: 'Weiter',
  }),
  schreiben: (s) => {
    const open = s.players.filter((p) => !p.ready);
    return {
      page: () => middle(html`<h1 class="stage-title">Denkt euch was aus</h1><div class="stack" data-part="players"></div>`),
      parts: { players: html`<p class="stage-huge">${s.players.length - open.length} von ${s.players.length}</p><p class="stage-text">sind fertig${open.length && open.length <= 5 ? `, es fehlen noch ${open.map((p) => p.name).join(', ')}` : ''}</p>` },
      next: 'Spielphase starten',
      ask: open.length ? { title: 'Schon starten?', message: `Noch nicht fertig: ${open.map((p) => p.name).join(', ')}. Was gespeichert ist, kommt vor, der Rest fehlt.`, confirmLabel: 'Trotzdem starten' } : null,
    };
  },
  kategorie: (s) => ({
    page: () => middle(html`<p class="stage-crumb">Kategorie ${s.round} von ${s.rounds}</p><h1 class="stage-huge">${s.category.title}</h1>`),
    next: 'Los geht es',
  }),
  frage: (s) => ({
    page: () => html`${crumb(s)}<div class="stage-ask"><h1 class="stage-question">${s.question.title}</h1>${s.question.image ? html`<img class="photo" src="/mit/bild/${s.question.image}?gross=1" alt="Foto zur Frage">` : ''}</div>
      <div class="timer" data-timer><span class="stage-seconds" data-seconds></span><div class="timer-bar"><span></span></div><span class="stage-text" data-part="answered"></span></div>
      <div class="stage-options" data-options hidden>${s.question.options.map((o, i) => html`<div class="option option--${i}">${shape(i)}<span>${o}</span></div>`)}</div>`,
    parts: { answered: html`${s.answered} von ${s.guessers} getippt` },
    next: 'Auflösen', quiet: true,
    after: (root) => {
      play('start');
      countdown($('[data-timer]', root), s, () => { $('[data-options]', root).hidden = false; }, () => play('tick'));
    },
  }),
  ergebnis: (s) => {
    const { correct, options, title, author } = s.question;
    const winner = s.winner && (byId(s, s.winner.id) ?? { name: s.winner.name, avatar: 0 });
    return {
      page: () => middle(html`<p class="stage-text">${title}</p>
        <h1 class="stage-solution option option--${correct}">${shape(correct)}<span>${options[correct]}</span></h1>
        <p class="stage-lead">${s.right ? `${s.right} von ${s.guessers} ${s.right === 1 ? 'lag' : 'lagen'} richtig` : 'Niemand lag richtig'}</p>
        ${winner ? html`<div class="row stage-fastest"><span>Am schnellsten:</span>${chip(winner)}<span>+${s.winner.gained}</span></div>` : ''}
        <p class="stage-text">Frage von ${author}</p>`),
      after: () => play('solution'),
      next: 'Weiter',
    };
  },
  auslosung: (s) => ({
    page: () => middle(html`<h1 class="stage-title">Wahrheit oder Pflicht</h1><ol class="draw">${s.victims.map((id) => html`<li>${faces(s, [id])}</li>`)}</ol>`),
    after: () => { play('roll', 1.2); },
    next: `${byId(s, s.victims[0])?.name ?? 'Weiter'} fängt an`,
  }),
  strafe: (s) => {
    const { choice, alcohol, failed, passed_by: from } = s.victim;
    const drink = choice?.kind === 'trinken';
    const who = html`<div class="stage-who"><span class="stage-face">${picture(byId(s, s.victim.id))}</span><h1 class="stage-title">${s.victim.name}${choice ? '' : ' ist dran'}</h1></div>`;
    return {
      more: choice?.kind,
      page: () => middle(choice ? html`${who}<p class="stage-choice stage-choice--${choice.kind}">${failed ? 'Nicht geschafft' : drink && !alcohol ? 'Kleine Aufgabe' : penaltyName[choice.kind]}</p>
          <p class="stage-dare-text">${drink && alcohol ? `${sipsText(s.rules.sips)}. Prost!` : choice.text}</p><div class="stage-text" data-part="votes"></div>`
        : html`${who}${from ? html`<p class="stage-text">${from} hat den Joker gezogen</p>` : ''}
          <div class="stage-choices"><button type="button" class="option option--1" data-choose="wahrheit">Wahrheit</button><button type="button" class="option option--0" data-choose="pflicht">Pflicht</button><button type="button" class="option option--2" data-choose="trinken">${alcohol ? `${sipsText(s.rules.sips)} trinken` : 'Kleine Aufgabe'}</button></div>`),
      parts: choice ? { votes: votes(s.votes) } : {},
      next: !choice ? 'Überspringen' : 'Weiter', quiet: !choice || (s.votes && s.votes.verdict === null),
    };
  },
  prost: (s) => {
    const tasks = s.players.filter((p) => p.task);
    return {
      page: () => middle(html`${s.drinkers.length ? html`<h1 class="stage-title">${s.drinkers.length === 1 ? 'Trinkt' : 'Trinken'} ${sipsText(s.rules.rest_sips)}</h1>${people(s, s.drinkers)}` : html`<h1 class="stage-title">Kleine Aufgabe</h1>`}
        ${tasks.length ? html`<ul class="small-tasks">${tasks.map((p) => html`<li>${chip(p)}<span>${p.task}</span></li>`)}</ul>` : ''}`),
      next: 'Weiter',
    };
  },
  rangliste: (s) => ({
    page: () => html`<h1 class="stage-title">Rangliste</h1>${s.water ? html`<p class="stage-text">Wasserrunde: Alle trinken ein Glas Wasser.</p>` : ''}${table(s.players)}`,
    next: 'Nächste Kategorie',
  }),
  preise: (s) => ({
    page: () => html`<div class="prizes">${s.prizes.map((p, i) => html`<div class="stage-middle" data-turn ${i ? html`hidden` : ''}><p class="stage-crumb">${p.title}</p>
      ${p.who.length > 1 ? people(s, p.who) : html`<span class="stage-face">${picture(byId(s, p.who[0]))}</span>`}
      <h${i ? 2 : 1} class="stage-huge">${p.who.length > 3 ? `${p.who.length} gleichauf` : p.who.map((id) => byId(s, id).name).join(' und ')}</h${i ? 2 : 1}><p class="stage-lead">${p.text}</p></div>`)}</div>`,
    after: () => play('solution'),
    next: 'Weiter',
  }),
  ende: (s) => ({
    page: () => html`<h1 class="stage-title" data-title>Siegerehrung</h1><div data-finale></div>`,
    after: (root) => finale($('[data-finale]', root), s.players, (text) => { $('[data-title]', root).textContent = text; }),
    next: null,
  }),
};

function votes(v) {
  if (!v) return html``;
  if (v.verdict !== null) return html`<strong>${v.verdict ? 'Die Gruppe sagt: geschafft!' : 'Die Gruppe sagt: nicht geschafft!'}</strong>`;
  return v.yes + v.no ? html`${v.yes} geschafft, ${v.no} nicht geschafft` : html`Geschafft? Urteilt am Handy.`;
}

/** Pause, von Hand oder als Countdown zum neuen Jahr. */
export function pauseView({ paused }) {
  if (!paused.until) return { page: () => middle(html`<h1 class="stage-huge">Pause</h1><p class="stage-lead">Gleich geht es weiter.</p>`), next: 'Weiterspielen' };
  return {
    page: () => middle(html`<h1 class="stage-title" data-title>${paused.trial ? 'Probe' : 'Gleich ist es so weit'}</h1><p class="stage-clock" data-clock role="timer"></p>`),
    after: (root) => untilMidnight($('[data-clock]', root), paused.until, () => {
      $('[data-title]', root).textContent = paused.trial ? 'So sieht es aus' : 'Prost!';
      confetti(root);
      play('cheer');
    }, () => play('tick')),
    next: 'Weiterspielen',
  };
}
