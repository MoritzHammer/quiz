// Die Regeln in Worten, immer passend zu den Einstellungen. Für die Erklärung am Anfang und zum Nachlesen.
import { html } from '/kit/js/dom.js';
import { shape } from '/mit/avatar.js';

export const sipsText = (n) => `${n} ${n === 1 ? 'Schluck' : 'Schlucke'}`;

/** So viele Fragen kommen höchstens zusammen. */
export function played({ rules, players }) {
  const written = players.length * Math.min(rules.per_player, rules.rounds);
  return rules.questions ? Math.min(rules.questions, written) : written;
}

/** Geschätzt: je Frage 20 Sekunden zum Lesen und Auflösen, je Strafe 45, dazu zehn Minuten zum Schreiben. */
export function duration(s) {
  const penalties = Math.min(s.rules.losers, Math.ceil((s.players.length - 1) / 2));
  const minutes = 10 + (played(s) * (s.rules.seconds + 20 + penalties * 45)) / 60;
  const steps = Math.max(1, Math.round(minutes / 15));
  if (steps < 4) return `${steps * 15} Minuten`;
  return `${(steps / 4).toLocaleString('de-DE')} ${steps === 4 ? 'Stunde' : 'Stunden'}`;
}

function rest({ losers, rest_sips: sips }) {
  if (losers >= 20 || !sips) return '';
  return losers ? ` Alle anderen, die falsch lagen, trinken ${sipsText(sips)}.` : `Alle, die falsch lagen, trinken ${sipsText(sips)}.`;
}

function penalty(rules) {
  const { losers } = rules;
  const text = { 0: '', 1: 'Eine Person, die falsch lag, wird ausgelost.', 20: 'Alle, die falsch lagen, sind der Reihe nach dran.' }[losers] ?? `${losers} Leute, die falsch lagen, werden ausgelost und sind der Reihe nach dran.`;
  return `${text}${rest(rules)}` || 'Diesmal ohne Strafe.';
}

const steps = (rules) => [
  ['Denkt euch was aus', `Jeder schreibt am Handy ${rules.per_player === 1 ? 'eine Frage' : `${rules.per_player} Fragen`} mit vier Antworten, dazu eine Wahrheit und eine Pflicht für die anderen.`],
  ['Tippt', `Die Frage steht hier, getippt wird am Handy. Ihr habt ${rules.seconds} Sekunden. Wer die Frage geschrieben hat, setzt aus.`],
  ['Sammelt Punkte', 'Je schneller richtig, desto mehr. Auch eine gute Frage bringt Punkte: Jemand muss sie wissen und jemand nicht.'],
  ['Wer falsch liegt, zahlt', penalty(rules)],
  ...(rules.losers ? [['Wahrheit, Pflicht oder trinken', `Was euch trifft, hat jemand von euch geschrieben. Mitmachen bringt 200 Punkte. Wer nicht will, trinkt ${sipsText(rules.sips)}, gern auch ohne Alkohol.`]] : []),
];

/** step: nur der erste Punkt ist zu sehen, die anderen deckt der Knopf „Weiter“ auf. */
export const rulesList = (rules, step = false) => html`<ol class="rules">${steps(rules).map(([title, text], i) => html`
  <li class="rule" ${step && i ? html`hidden` : ''}>${shape(i % 4)}<div><strong>${title}</strong><p class="body-copy">${text}</p></div></li>`)}</ol>`;
