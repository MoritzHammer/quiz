// Deutsch oder Englisch, je Quiz. Im Code steht der deutsche Text, das Wörterbuch englisch.js kennt ihn auf Englisch.
import { html as plain } from '/kit/js/dom.js';
import { confirmDialog as confirmKit, openModal as openKit } from '/kit/js/ui.js';
import { WORDS } from './englisch.js';

let english = false;
export const isEnglish = () => english;
/** Für Zahlen und Tage. */
export const locale = () => (english ? 'en-GB' : 'de-DE');

export function setLang(lang) {
  english = lang === 'en';
  document.documentElement.lang = english ? 'en' : 'de';
  const help = document.querySelector('[data-help]');
  if (help) { help.title = t('So geht’s'); help.setAttribute('aria-label', help.title); }
}

/** Leerzeichen am Rand bleiben, Zahlen zählen nicht: „Dein Name braucht 1 bis 16 Zeichen.“ steht als „Dein Name braucht # bis # Zeichen.“ im Wörterbuch. */
function word(text) {
  const [, before, core, after] = text.match(/^(\s*)([\s\S]*?)(\s*)$/);
  const key = core.replace(/\s+/g, ' ');
  if (WORDS[key]) return before + WORDS[key] + after;
  const numbers = key.match(/\d+/g) ?? [];
  const found = WORDS[key.replace(/\d+/g, '#')];
  return found ? before + found.replace(/#/g, () => numbers.shift()) + after : text;
}

/** t('Weiter') oder t`Platz ${n} von ${of}`. Werte kommen unverändert hinein, darum gehen Namen und Fragen nie durch das Wörterbuch. */
export function t(text, ...values) {
  if (typeof text === 'string') return english ? word(text) : text;
  const joined = text.join('{}');
  return (english ? word(joined) : joined).replace(/\{\}/g, () => String(values.shift()));
}

const HOLE = '\u0001';
const known = new WeakMap();

/** Übersetzt das Feste in einer Vorlage: Text zwischen den Tags und was man hört oder als Platzhalter sieht. */
function translated(strings) {
  if (!known.has(strings)) {
    const say = (text) => (/[a-zäöü]{2}/i.test(text) ? word(text.replaceAll(HOLE, '{}')).replaceAll('{}', HOLE) : text);
    known.set(strings, strings.join(HOLE)
      .replace(/(^|>)([^<>]+)(?=<|$)/g, (_, tag, text) => tag + say(text))
      .replace(/(aria-label|placeholder|title|alt)="([^"]+)"/g, (_, name, text) => `${name}="${say(text)}"`)
      .split(HOLE));
  }
  return known.get(strings);
}

/** Wie html aus dem Kit, nur in der Sprache des Quiz. */
export const html = (strings, ...values) => plain(english ? translated(strings) : strings, ...values);

/** Die Knöpfe, die das Kit selbst beschriftet. */
function relabel() {
  if (!english) return;
  const dialog = [...document.querySelectorAll('.modal-backdrop')].at(-1);
  for (const el of dialog?.querySelectorAll('.modal-head [data-close]') ?? []) { el.setAttribute('aria-label', 'Close dialog'); el.title = 'Close'; }
  for (const el of dialog?.querySelectorAll('[data-cancel]') ?? []) el.textContent = 'Cancel';
}
export function openModal(options) { const modal = openKit(options); relabel(); return modal; }
export function confirmDialog(options) { const answer = confirmKit(options); relabel(); return answer; }
