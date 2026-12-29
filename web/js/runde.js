// Ansichten des großen Bildschirms für alles, was man zu mehreren macht: Teams, Trinkpartner, Wetten, Beweisfotos.
import { $ } from '/kit/js/dom.js';
import { chip, teamName } from '/mit/avatar.js';
import { countdown } from '/mit/live.js';
import { table } from './rangliste.js';
import { either, partnerName, pay, pays } from '/mit/worte.js';
import { play } from './ton.js';
import { html, locale, t } from '/mit/sprache.js';

const SLIDE_MS = 5000;
const middle = (content) => html`<div class="stage-middle">${content}</div>`;
const byIds = (s, ids) => ids.map((id) => s.players.find((p) => p.id === id)).filter(Boolean).map((p) => chip(p));

/** Erst wie die Teams stehen und wer trinkt, dann die Tabelle aller. */
function standings(s) {
  const losers = s.team_losers.map((t) => teamName(t));
  const title = losers.length ? `${losers.join(t(' und '))} ${losers.length === 1 ? pays(s.team_sips) : pay(s.team_sips)}` : either('Kein Team trinkt', 'Kein Team muss ran');
  return html`<div class="prizes"><div class="stage-middle" data-turn><h1 class="stage-title">${title}</h1>
      <ol class="team-table">${s.teams.map((t) => html`<li class="option option--${t.id}"><span class="grow">${teamName(t.id)}</span><span>${t.score.toLocaleString(locale())} im Schnitt</span></li>`)}</ol></div>
    <div class="stack" data-turn hidden><h2 class="stage-title">Rangliste</h2>${water(s)}${table(s.players)}</div></div>`;
}

const water = (s) => (s.water ? html`<p class="stage-text">Wasserrunde: Alle trinken ein Glas Wasser.</p>` : '');

export const groupPhases = {
  teams: (s) => ({
    page: () => {
      const teams = [...new Set(s.players.map((p) => p.team))].filter((t) => t !== null).sort();
      return html`<h1 class="stage-title">Die Teams</h1><div class="teams">${teams.map((t) => html`<section class="team"><h2 class="option option--${t}">${teamName(t)}</h2><div class="team-people">${s.players.filter((p) => p.team === t).map((p) => chip(p))}</div></section>`)}</div>`;
    },
    // Wer gerade noch dazukommt, soll auch in seinem Team stehen.
    more: String(s.players.length),
    after: () => play('roll', 1.2),
    next: t('Weiter'),
  }),
  partner: (s) => ({
    page: () => middle(html`<h1 class="stage-title">${partnerName()}</h1><div class="draw">${byIds(s, s.pair)}</div><p class="stage-lead">${either('Trinkt einer, trinkt der andere mit', 'Hat einer eine Aufgabe, bekommt der andere auch eine')}. Bis zur nächsten Kategorie.</p>`),
    after: () => play('roll', 1.2),
    next: either('Prost', 'Weiter'),
  }),
  wette: (s) => ({
    page: () => middle(html`<h1 class="stage-huge">Wetten?</h1><p class="stage-lead">${s.bets.poll ? t('Gleich wird abgestimmt. Wer für die Person mit den meisten Stimmen ist, gewinnt.') : s.bets.estimate ? t('Gleich kommt eine Schätzfrage. Wer zur besseren Hälfte gehört, gewinnt.') : t('Schafft ihr die nächste Frage? Setzt eure Punkte am Handy.')}</p>
      <div class="timer" data-timer><span class="stage-seconds" data-seconds></span><div class="timer-bar"><span></span></div><span class="stage-text" data-part="in"></span></div>`),
    parts: { in: html`${s.bets.in} von ${s.bets.of} dabei` },
    after: (root) => { play('drum'); countdown($('[data-timer]', root), s, undefined, () => play('tick')); },
    next: t('Zur Frage'), quiet: true,
  }),
  rangliste: (s) => ({
    page: () => (s.teams?.length ? standings(s) : html`<h1 class="stage-title">Rangliste</h1>${water(s)}${table(s.players)}`),
    next: t('Nächste Kategorie'),
  }),
  diashow: (s) => ({
    page: () => html`<h1 class="stage-crumb">Beweisfotos</h1><div class="prizes">${s.slides.map(({ name, text, image }, i) => html`<figure class="slide" data-turn ${i ? html`hidden` : ''}><img class="photo" src="/mit/bild/${image}?gross=1" alt="Beweisfoto von ${name}"><figcaption class="stage-lead">${name}: ${text}</figcaption></figure>`)}</div>`,
    // Läuft von selbst bis zum letzten Bild. Wer schneller will, drückt weiter.
    after: (root) => {
      const first = $('.slide', root);
      let shown = first;
      const timer = setInterval(() => {
        const now = $('.slide:not([hidden])', root);
        if (!first.isConnected || !now?.nextElementSibling) { clearInterval(timer); return; }
        if (now !== shown) { shown = now; return; }
        now.hidden = true;
        shown = now.nextElementSibling;
        shown.hidden = false;
      }, SLIDE_MS);
    },
    next: t('Weiter'),
  }),
};
