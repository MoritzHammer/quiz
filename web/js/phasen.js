// Was der große Bildschirm in jeder Phase zeigt. Immer nur eine Sache, groß genug fürs andere Ende des Zimmers.
import { $ } from '/kit/js/dom.js';
import { chip, picture, shape } from '/mit/avatar.js';
import { writers } from '/mit/fertig.js';
import { countdown, untilMidnight } from '/mit/live.js';
import { confetti, finale } from './rangliste.js';
import { either, sipsText } from '/mit/worte.js';
import { rulesList } from '/mit/regeln.js';
import { groupPhases } from './runde.js';
import { headlinePhases } from './schlagzeile.js';
import { play } from './ton.js';
import { html, locale, t } from '/mit/sprache.js';

const penaltyName = { wahrheit: 'Wahrheit', pflicht: 'Pflicht', trinken: 'Trinken' };
const byId = (s, id) => s.players.find((p) => p.id === id);
const faces = (s, ids) => ids.map((id) => byId(s, id)).filter(Boolean).map((p) => chip(p));
const people = (s, ids) => html`<div class="people people--${ids.length > 8 ? 'many' : 'few'}">${faces(s, ids)}</div>`;
const middle = (content) => html`<div class="stage-middle">${content}</div>`;
const crumb = (s) => html`<p class="stage-crumb">${s.double ? t('Letzte Frage, zählt doppelt') : s.doubled ? t('Doppelte Strafe') : t`${s.category.title}, Frage ${s.index + 1} von ${s.count}`}</p>`;

/** Von wem die Frage kommt. Wer nicht mehr mitspielt, behält den Namen. */
const from = (s) => html`<div class="stage-from"><span>Frage von</span>${chip(byId(s, s.question.author_id) ?? { name: s.question.author, avatar: 0 })}</div>`;

/** Je länger die längste Antwort, desto kleiner stehen alle. */
const size = (texts) => { const n = Math.max(0, ...texts.map((t) => t.length)); return n > 60 ? 'is-long is-longer' : n > 28 ? 'is-long' : ''; };

/** Je Phase: page (einmal je Schritt), parts (was sich darin ändert), next (Text des Hauptknopfs), after (nach dem Zeichnen). */
export const phases = {
  ...groupPhases,
  ...headlinePhases((s) => glasses(s)),
  lobby: (s) => ({
    page: () => html`<div class="lobby">
        <div class="stack lobby-join"><img class="qr" src="/api/spiel/qr.svg?code=${s.code}" alt="QR-Code zum Mitspielen" width="400" height="400">
          <p class="body-copy">Oder <strong>${s.link.replace(/^https?:\/\//, '')}</strong> mit dem Code</p><p class="stage-code">${s.code}</p></div>
        <div class="stack grow"><div data-part="logo"></div><p class="stage-crumb" data-part="name"></p><h1 class="stage-title">Scannen und mitspielen</h1><div data-part="hint"></div><div data-part="players"></div></div>
      </div>`,
    parts: {
      name: html`${s.name}`,
      logo: s.logo ? html`<img class="stage-logo" src="/mit/bild/${s.logo}?gross=1" alt="">` : html``,
      hint: /\/\/(localhost|127\.)/.test(s.link) ? html`<div class="alert-box"><strong>Handys erreichen diese Adresse nicht</strong><span>Starte das Spiel mit PUBLIC_URL, siehe SETUP.md.</span></div>` : html``,
      players: s.players.length ? html`<p class="stage-text"><strong>${s.players.length} dabei${s.rules.early ? t`, ${s.players.filter((p) => p.ready).length} mit dem Schreiben fertig` : ''}</strong></p>${s.rules.early ? writers(s.players) : people(s, s.players.map((p) => p.id))}` : html`<p class="stage-text">Noch ist niemand da.</p>`,
    },
    next: t('Spiel starten'), disabled: s.players.length < 2,
  }),
  erklaerung: (s) => ({
    page: () => html`<h1 class="stage-crumb">So geht es</h1>${rulesList(s.rules, true)}`,
    next: t('Weiter'),
  }),
  schreiben: (s) => {
    const open = s.players.filter((p) => !p.ready);
    return {
      page: () => middle(html`<h1 class="stage-title">Denkt euch was aus</h1><div class="stack" data-part="players"></div>`),
      parts: { players: html`<p class="${s.players.length > 8 ? 'stage-lead' : 'stage-title'}">${s.players.length - open.length} von ${s.players.length} sind fertig</p>${writers(s.players)}` },
      next: t('Spielphase starten'),
      ask: open.length ? { title: t('Schon starten?'), message: t`Noch nicht fertig: ${open.map((p) => p.name).join(', ')}. Was gespeichert ist, kommt vor, der Rest fehlt.`, confirmLabel: t('Trotzdem starten') } : null,
    };
  },
  kategorie: (s) => ({
    page: () => middle(html`<p class="stage-crumb">Kategorie ${s.round} von ${s.rounds}</p><h1 class="stage-huge">${s.category.title}</h1>`),
    next: t('Los geht es'),
  }),
  frage: (s) => ({
    page: () => html`<div class="stage-top">${crumb(s)}${from(s)}</div>${s.question.multi ? html`<p class="stage-several">Mehrere Antworten sind richtig</p>` : ''}<div class="stage-ask"><h1 class="stage-question">${s.question.title}</h1>${s.question.image ? html`<img class="photo" src="/mit/bild/${s.question.image}?gross=1" alt="Foto zur Frage">` : ''}</div>
      <div class="timer" data-timer><span class="stage-seconds" data-seconds></span><div class="timer-bar"><span></span></div><span class="stage-text" data-part="answered"></span></div>
      ${s.question.poll ? html`<p class="stage-lead" data-options hidden>Wählt am Handy jemanden aus der Runde.</p>` : s.question.estimate ? html`<p class="stage-lead" data-options hidden>Tippt eure Zahl am Handy ein${s.question.unit ? ` (${s.question.unit})` : ''}.</p>` : html`<div class="stage-options ${size(s.question.options)}" data-options hidden>${s.question.options.map((o, i) => html`<div class="option option--${i}">${shape(i)}<span>${o}</span></div>`)}</div>`}`,
    parts: { answered: html`${s.answered} von ${s.guessers} ${s.question.poll ? t('haben gewählt') : t('getippt')}` },
    next: t('Auflösen'), quiet: true,
    after: (root) => {
      play('start');
      countdown($('[data-timer]', root), s, () => { $('[data-options]', root).hidden = false; }, () => play('tick'));
    },
  }),
  ergebnis: (s) => {
    if (s.question.poll) return polled(s);
    if (s.question.estimate) return estimated(s);
    const { corrects, options, title } = s.question;
    const winner = s.winner && (byId(s, s.winner.id) ?? { name: s.winner.name, avatar: 0 });
    return {
      page: () => middle(html`<p class="stage-text">${title}</p>
        <h1 class="stage-solutions ${corrects.length > 1 ? 'is-several' : ''} ${size(corrects.map((i) => options[i]))}">${corrects.map((i) => html`<span class="stage-solution option option--${i}">${shape(i)}<span>${options[i]}</span></span>`)}</h1>
        <p class="stage-lead">${s.right ? t`${s.right} von ${s.guessers} ${s.right === 1 ? t('lag') : t('lagen')} richtig` : t('Niemand lag richtig')}</p>
        ${winner ? html`<div class="row stage-fastest"><span>Am schnellsten:</span>${chip(winner)}<span>+${s.winner.gained}</span></div>` : ''}
        ${from(s)}`),
      after: () => play('solution'),
      next: t('Weiter'),
    };
  },
  auslosung: (s) => ({
    page: () => middle(html`<h1 class="stage-title">Wahrheit oder Pflicht</h1><ol class="draw">${s.victims.map((id) => html`<li>${faces(s, [id])}</li>`)}</ol>`),
    after: () => { play('roll', 1.2); },
    next: t`${byId(s, s.victims[0])?.name ?? t('Weiter')} fängt an`,
  }),
  strafe: (s) => {
    const { choice, alcohol, failed, passed_by: joker } = s.victim;
    const drink = choice?.kind === 'trinken';
    const who = html`<div class="stage-who"><span class="stage-face">${picture(byId(s, s.victim.id))}</span><h1 class="stage-title">${s.victim.name}${choice ? '' : t(' ist dran')}</h1></div>`;
    return {
      more: choice?.kind,
      page: () => middle(choice ? html`${who}<p class="stage-choice stage-choice--${choice.kind}">${failed ? t('Nicht geschafft') : drink && !alcohol ? t('Kleine Aufgabe') : t(penaltyName[choice.kind])}</p>
          <p class="stage-dare-text">${drink && alcohol ? t`${sipsText(s.sips)}. Prost!` : choice.text}</p><div class="stage-text" data-part="votes"></div>`
        : html`${who}${joker ? html`<p class="stage-text">${joker} hat den Joker gezogen</p>` : ''}
          <div class="stage-choices"><button type="button" class="option option--1" data-choose="wahrheit">Wahrheit</button><button type="button" class="option option--0" data-choose="pflicht">Pflicht</button><button type="button" class="option option--2" data-choose="trinken">${alcohol ? t`${sipsText(s.sips)} trinken` : t('Kleine Aufgabe')}</button></div>`),
      parts: choice ? { votes: votes(s.votes) } : {},
      next: !choice ? t('Überspringen') : t('Weiter'), quiet: !choice || (s.votes && s.votes.verdict === null),
    };
  },
  prost: (s) => ({ page: () => middle(glasses(s, true)), next: t('Weiter') }),
  duell: (s) => ({
    page: () => middle(html`<h1 class="stage-huge">Duell</h1><div class="draw">${faces(s, s.duel.map((d) => d.id))}</div><p class="stage-lead">Wer tippt am schnellsten? Wer verliert, ${either('trinkt', 'bekommt eine kleine Aufgabe')}.</p>`),
    after: () => play('roll', 1.5),
    next: t('Los geht es'),
  }),
  tippen: (s) => ({
    page: () => html`<h1 class="stage-title">Tippt, so schnell ihr könnt</h1>
      <div class="timer" data-timer><span class="stage-seconds" data-seconds></span><div class="timer-bar"><span></span></div></div>
      ${s.duel.map((d, i) => html`<div class="race"><div class="race-head">${faces(s, [d.id])}<span class="stage-seconds" data-taps></span></div><div class="race-lane"><span class="race-bar option--${i}"></span></div></div>`)}`,
    after: (root) => { play('start'); countdown($('[data-timer]', root), s, () => play('drum'), () => play('tick')); },
    update: (root) => {
      const most = Math.max(60, ...s.duel.map((d) => d.taps));
      for (const [i, row] of [...root.querySelectorAll('.race')].entries()) {
        $('[data-taps]', row).textContent = String(s.duel[i].taps);
        $('.race-bar', row).style.setProperty('--done', `${(s.duel[i].taps / most) * 100}%`);
      }
    },
    next: t('Beenden'), quiet: true,
  }),
  duellende: (s) => {
    const winner = s.duel.find((d) => !s.duel_losers.includes(d.id));
    return {
      page: () => middle(html`${winner ? html`<span class="stage-face">${picture(byId(s, winner.id))}</span><h1 class="stage-title">${byId(s, winner.id).name} gewinnt das Duell</h1>` : html`<h1 class="stage-title">Unentschieden</h1>`}
        <p class="stage-lead">${s.duel.map((d) => d.taps).sort((x, y) => y - x).join(t(' zu '))}</p>${glasses(s)}`),
      after: () => play('solution'),
      next: t('Weiter'),
    };
  },
  ereignis: (s) => {
    const [title, text] = {
      runde: [t('Alle trinken'), t('Einen Schluck, egal ob mit oder ohne Alkohol. Prost!')],
      regel: [t('Neue Regel'), t`${s.house_rule} Gilt zehn Minuten.`],
      doppelt: [t('Doppelte Strafe'), t('Bei der nächsten Frage zählen alle Strafen doppelt.')],
    }[s.event];
    return { page: () => middle(html`<h1 class="stage-huge">${title}</h1><p class="stage-dare-text">${text}</p>`), after: () => play('drum'), next: t('Weiter') };
  },
  preise: (s) => ({
    page: () => html`<div class="prizes">${s.prizes.map((p, i) => html`<div class="stage-middle" data-turn ${i ? html`hidden` : ''}><p class="stage-crumb">${p.title}</p>
      ${p.who.length > 1 ? people(s, p.who) : html`<span class="stage-face">${picture(byId(s, p.who[0]))}</span>`}
      <h${i ? 2 : 1} class="stage-huge">${p.who.length > 3 ? t`${p.who.length} gleichauf` : p.who.map((id) => byId(s, id).name).join(t(' und '))}</h${i ? 2 : 1}><p class="stage-lead">${p.text}</p></div>`)}</div>`,
    after: () => play('solution'),
    next: t('Weiter'),
  }),
  ende: (s) => ({
    page: () => html`<h1 class="stage-title" data-title>Siegerehrung</h1><div data-finale></div>`,
    after: (root) => finale($('[data-finale]', root), s.players, (text) => { $('[data-title]', root).textContent = text; }),
    next: s.recap ? t('Rückblick teilen') : null,
  }),
};

function votes(v) {
  if (!v) return html``;
  if (v.verdict !== null) return html`<strong>${v.verdict ? t('Die Gruppe sagt: geschafft!') : t('Die Gruppe sagt: nicht geschafft!')}</strong>`;
  return v.yes + v.no ? html`${v.yes} geschafft, ${v.no} nicht geschafft` : html`Geschafft? Urteilt am Handy.`;
}

/** Abstimmung: wer die meisten Stimmen hat. Getrunken wird im nächsten Schritt. */
function polled(s) {
  const { who, votes: most, points } = s.elected;
  const names = who.map((id) => byId(s, id)?.name).filter(Boolean);
  return {
    page: () => middle(html`<p class="stage-text">${s.question.title}</p>
      ${who.length === 1 ? html`<span class="stage-face">${picture(byId(s, who[0]))}</span>` : ''}
      <h1 class="stage-huge">${names.length > 3 ? t`${names.length} gleichauf` : names.join(t(' und ')) || t('Niemand hat gewählt')}</h1>
      ${names.length > 3 ? people(s, who) : ''}
      ${names.length ? html`<p class="stage-lead">${most} von ${s.answered} Stimmen${names.length > 1 ? t(' je Person') : ''}, +${points} Punkte</p>` : ''}
      ${from(s)}`),
    after: () => play('solution'),
    next: t('Weiter'),
  };
}

/** Schätzfrage: die Zahl und wer am nächsten dran war. */
function estimated(s) {
  const { number, unit, title } = s.question;
  const text = (n) => `${n.toLocaleString(locale())} ${unit}`.trim();
  const winner = s.winner && byId(s, s.winner.id);
  return {
    page: () => middle(html`<p class="stage-text">${title}</p><h1 class="stage-huge">${text(number)}</h1>
      ${winner ? html`<p class="stage-lead">Am nächsten dran</p><div class="row stage-fastest">${chip(winner)}<span>mit ${text(s.winner.value)}</span></div>` : html`<p class="stage-lead">Niemand hat geschätzt</p>`}
      ${from(s)}`),
    after: () => play('solution'),
    next: t('Weiter'),
  };
}

/** Wer jetzt trinkt und wer stattdessen eine kleine Aufgabe hat. main: Das ist die Überschrift der Ansicht. */
function glasses(s, main = false) {
  const drinkers = s.glasses.filter((g) => g.sips);
  const tasks = s.glasses.filter((g) => g.task);
  const title = drinkers.length ? `${drinkers.length === 1 ? t('Trinkt') : t('Trinken')} ${sipsText(drinkers[0].sips)}` : t('Kleine Aufgabe');
  if (!s.glasses.length) return html``;
  return html`${main ? html`<h1 class="stage-title">${title}</h1>` : html`<p class="stage-lead">${title}</p>`}
    ${drinkers.length ? people(s, drinkers.map((g) => g.id)) : ''}
    ${tasks.length ? html`<ul class="small-tasks">${tasks.map((g) => html`<li>${faces(s, [g.id])}<span>${g.task}</span></li>`)}</ul>` : ''}`;
}

/** Pause, von Hand oder als Countdown. */
export function pauseView({ paused, wish }) {
  if (!paused.until) return { page: () => middle(html`<h1 class="stage-huge">Pause</h1><p class="stage-lead">Gleich geht es weiter.</p>`), next: t('Weiterspielen') };
  return {
    page: () => middle(html`<h1 class="stage-title" data-title>${paused.trial ? t('Probe') : t('Gleich ist es so weit')}</h1><p class="stage-clock" data-clock role="timer"></p>`),
    after: (root) => untilMidnight($('[data-clock]', root), paused.until, wish, () => {
      $('[data-title]', root).textContent = paused.trial ? t('So sieht es aus') : either('Prost!', 'Jetzt!');
      confetti(root);
      play('cheer');
    }, () => play('tick')),
    next: t('Weiterspielen'),
  };
}
