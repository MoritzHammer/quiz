// Kurz erklärt, wie das Spiel geht: von selbst beim ersten Öffnen des Links, danach über den Knopf oben.
import { api } from '/kit/js/api.js';
import { $, html } from '/kit/js/dom.js';
import { openModal } from '/kit/js/ui.js';
import { shape } from './avatar.js';

const KEY = 'quiz_erklaert';

function punish({ losers }, drink) {
  if (losers === 0) return drink ? 'Wer falsch liegt, trinkt.' : 'Diesmal ohne Strafe, es geht nur um Punkte.';
  if (losers >= 20) return 'Alle, die falsch liegen, müssen ran: Wahrheit, Pflicht oder trinken.';
  return `Von allen, die falsch liegen, ${losers === 1 ? 'wird jemand' : 'werden welche'} ausgelost: Wahrheit, Pflicht oder trinken.${drink ? ' Die übrigen trinken einfach.' : ''}`;
}

/** rules fehlt, solange der Code noch nicht eingetippt ist. Dann steht nur da, was immer stimmt. */
const steps = (rules) => [
  rules?.early ? ['Jetzt schon schreiben', 'Denk dir Fragen über euch aus, dazu eine Wahrheit und eine Pflicht. Die Kategorien sind nur grobe Themen. Am Abend öffnest du denselben Link wieder.']
    : ['Schreiben', 'Alle denken sich Fragen über die Runde aus, dazu eine Wahrheit und eine Pflicht.'],
  ['Raten', 'Die Frage steht auf dem großen Bildschirm, du tippst hier. Richtig gibt Punkte.'],
  ...(rules?.polls ? [['Abstimmen', 'Manchmal wählt ihr jemanden. Die meisten Stimmen heißen: trinken und Punkte.']] : []),
  ...(rules?.headlines ? [['Schlagzeilen', 'Du lädst ein Foto zu einer frechen Überschrift hoch. Alle geben Daumen hoch oder runter.']] : []),
  ['Strafe', `${rules ? punish(rules, rules.rest_sips > 0) : 'Wer falsch liegt, muss ran oder trinkt.'} Ohne Alkohol gibt es eine kleine Aufgabe.`],
  ['Gewinnen', 'Wer am Ende die meisten Punkte hat.'],
];

let open = false;

/** Name und Regeln des Spiels. Ohne Antwort lieber allgemein erklären als gar nicht. */
export const about = (code) => api.get(`/mit/api/regeln?code=${encodeURIComponent(code)}`).catch(() => null);

async function explain(quiz) {
  if (open) return;
  open = true;
  const rules = await quiz;
  const modal = openModal({
    title: 'So geht’s', size: 'small', focus: '.how',
    body: html`<div class="stack"><p class="body-copy">Ein Quiz über euch selbst. Wer falsch liegt, muss ran oder trinkt.</p>
      <ol class="how" tabindex="-1">${steps(rules).map(([title, text], i) => html`<li>${shape(i % 4)}<div><strong>${title}</strong><p class="body-copy">${text}</p></div></li>`)}</ol>
      <button type="button" class="btn btn--primary is-big" data-close>Alles klar</button></div>`,
  });
  await modal.done;
  open = false;
  // Erst jetzt merken: Wer die Seite vorher schließt, bekommt es noch einmal zu sehen. Im privaten Modus geht das nicht.
  try { localStorage.setItem(KEY, '1'); } catch { /* dann eben beim nächsten Mal wieder */ }
}

export function explainOnce(quiz) {
  let seen = null;
  try { seen = localStorage.getItem(KEY); } catch { /* wie beim ersten Mal */ }
  if (!seen) explain(quiz);
}

export const helpButton = (quiz) => $('[data-help]').addEventListener('click', () => explain(quiz()));
