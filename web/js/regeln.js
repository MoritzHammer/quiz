// Die Regeln in Worten, immer passend zu den Einstellungen. Für die Erklärung am Anfang und zum Nachlesen.
import { html } from '/kit/js/dom.js';
import { shape } from '/mit/avatar.js';
import { either, partnerName, pay, pays } from '/mit/worte.js';


/** So viele Fragen kommen höchstens zusammen. */
export function played({ rules, players, stock }) {
  const written = players.length * Math.min(rules.per_player, rules.rounds) + stock.reduce((sum, s) => sum + s.count, 0);
  return rules.questions ? Math.min(rules.questions, written) : written;
}

/** Geschätzt: je Frage 20 Sekunden zum Lesen und Auflösen, je Strafe 45, je Schlagzeile 40, dazu zehn Minuten zum Schreiben. */
export function duration(s) {
  const penalties = Math.min(s.rules.losers, Math.ceil((s.players.length - 1) / 2));
  const minutes = 10 + (played(s) * (s.rules.seconds + 20 + penalties * 45) + (s.rules.headlines ? s.players.length * 40 : 0)) / 60;
  const steps = Math.max(1, Math.round(minutes / 15));
  if (steps < 4) return `${steps * 15} Minuten`;
  return `${(steps / 4).toLocaleString('de-DE')} ${steps === 4 ? 'Stunde' : 'Stunden'}`;
}

function rest({ losers, rest_sips: sips }) {
  if (losers >= 20 || !sips) return '';
  return losers ? ` Alle anderen, die falsch lagen, ${pay(sips)}.` : `Alle, die falsch lagen, ${pay(sips)}.`;
}

function penalty(rules) {
  const { losers } = rules;
  const text = { 0: '', 1: 'Eine Person, die falsch lag, wird ausgelost.', 20: 'Alle, die falsch lagen, sind der Reihe nach dran.' }[losers] ?? `${losers} Leute, die falsch lagen, werden ausgelost und sind der Reihe nach dran.`;
  return `${text}${rest(rules)}` || 'Diesmal ohne Strafe.';
}

const hasSurprises = (rules) => rules.surprises > 0 && (rules.duels || rules.events);

const steps = (rules) => [
  ['Denkt euch was aus', rules.per_player ? `Jeder schreibt ${rules.per_player === 1 ? 'eine Frage' : `${rules.per_player} Fragen`}, dazu eine Wahrheit und eine Pflicht. Die Kategorien sind nur grobe Themen.` : 'Jeder schreibt eine Wahrheit und eine Pflicht. Die Fragen sind schon da.'],
  ['Tippt am Handy', `Ihr habt ${rules.seconds} Sekunden. Wer schnell richtig liegt, bekommt mehr Punkte. Bei der eigenen Frage setzt man aus.${rules.estimates ? ' Bei Schätzfragen zählt, wer am nächsten dran ist.' : ''}`],
  ...(rules.polls ? [['Manchmal wird abgestimmt', `Wer von uns würde eher …? Die Person mit den meisten Stimmen bekommt 500 Punkte und ${either(rules.sips === 1 ? 'einen Schluck' : `${rules.sips} Schlucke`, 'eine kleine Aufgabe')}.`]] : []),
  ...(rules.headlines ? [['Zwischendurch eine Schlagzeile', `Jeder hat ein Foto zu einer Überschrift. Ihr gebt Daumen hoch oder runter: 500 Punkte dazu oder weg. Bei runter und bei Gleichstand ${either('wird getrunken', 'gibt es eine kleine Aufgabe')}.`]] : []),
  ['Wer falsch liegt, zahlt', penalty(rules)],
  ...(rules.losers ? [
    [`Wahrheit, Pflicht oder ${either('trinken', 'kleine Aufgabe')}`, `Mitmachen bringt 200 Punkte. Wer kneift, ${pays(rules.sips)}.${either(' Ohne Alkohol gibt es stattdessen eine kleine Aufgabe.', '')}`],
    ...(rules.vote ? [['Die Gruppe urteilt', `Alle stimmen am Handy ab, ob es geschafft ist. Wenn nicht, ${either('wird getrunken', 'gibt es eine kleine Aufgabe')}.`]] : []),
    ...(rules.joker ? [['Ein Joker für jeden', 'Einmal am Abend darfst du deine Strafe an jemand anderen weitergeben.']] : []),
  ] : []),
  ...(rules.teams ? [['Ihr spielt in Teams', `Gleich wird ausgelost. Nach jeder Kategorie ${either('trinkt', 'bekommt')} das Team mit den wenigsten neuen Punkten${either('', ' kleine Aufgaben')}.`]] : []),
  ...(rules.partners || rules.bets ? [[[...(rules.partners ? [partnerName()] : []), ...(rules.bets ? ['Wetten'] : [])].join(' und '),
    `${rules.partners ? `Je Kategorie werden zwei ausgelost: ${either('Trinkt einer, trinkt der andere mit', 'Hat einer eine Aufgabe, bekommt der andere auch eine')}. ` : ''}${rules.bets ? `${rules.bets === 1 ? 'Einmal je Kategorie' : 'Vor jeder Frage'} könnt ihr Punkte darauf setzen, dass ihr richtig liegt.` : ''}`]] : []),
  ...(rules.finale || hasSurprises(rules) ? [['Rechnet mit allem', `${hasSurprises(rules) ? 'Zwischendurch gibt es Überraschungen. ' : ''}${rules.finale ? 'Die letzte Frage zählt doppelt.' : ''}`]] : []),
];

/** single: ein Punkt nach dem anderen, der Knopf „Weiter“ blättert. */
export const rulesList = (rules, single = false) => html`<ol class="rules ${single ? 'is-single' : ''}">${steps(rules).map(([title, text], i) => html`
  <li class="rule" ${single ? html`data-turn` : ''} ${single && i ? html`hidden` : ''}>${shape(i % 4)}<div><strong>${title}</strong><p class="body-copy">${text}</p></div></li>`)}</ol>`;
