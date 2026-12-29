// Profilbilder: zwölf Gesichter aus Grundformen oder das eigene Foto. Alles kommt vom eigenen Server.
import { html, t } from './sprache.js';

const HEADS = {
  kreis: html`<circle cx="32" cy="36" r="23"/>`,
  quadrat: html`<path d="M10 14h44v44H10z"/>`,
  dreieck: html`<path d="M32 8 60 58H4z"/>`,
  bogen: html`<path d="M8 58V34a24 24 0 0 1 48 0v24z"/>`,
};
const EYES = {
  punkte: html`<circle cx="25" cy="36" r="3"/><circle cx="39" cy="36" r="3"/>`,
  brille: html`<g class="face-line"><circle cx="24" cy="36" r="6"/><circle cx="40" cy="36" r="6"/><path d="M30 36h4"/></g><circle cx="24" cy="36" r="2"/><circle cx="40" cy="36" r="2"/>`,
  zwinkern: html`<circle cx="25" cy="36" r="3"/><path class="face-line" d="M35 37q4-4 8 0"/>`,
  muede: html`<path class="face-line" d="M21 36h8M35 36h8"/>`,
};
const MOUTHS = {
  lachen: html`<path d="M23 44h18a9 9 0 0 1-18 0z"/>`,
  schief: html`<path class="face-line" d="M25 48q8 2 14-4"/>`,
  oh: html`<circle cx="32" cy="48" r="4"/>`,
  bart: html`<path d="M20 46q6-6 12-1 6-5 12 1-6 5-12 2-6 3-12-2z"/>`,
};
const HATS = {
  party: html`<path class="mark-red" d="M32 0 42 18H22z"/><circle class="mark-yellow" cx="32" cy="2" r="3"/>`,
  krone: html`<path class="mark-yellow" d="M18 18V4l7 6 7-8 7 8 7-6v14z"/>`,
  zylinder: html`<path class="face-hat" d="M20 0h24v13h7v4H13v-4h7z"/>`,
};

// Kopf, Farbe, Augen, Mund, Hut, Name für Screenreader
const FACES = [
  ['kreis', 'yellow', 'punkte', 'lachen', 'party', 'Gelber Kreis mit Partyhut'],
  ['quadrat', 'blue', 'brille', 'schief', null, 'Blaues Quadrat mit Brille'],
  ['dreieck', 'red', 'punkte', 'oh', null, 'Rotes Dreieck, erstaunt'],
  ['bogen', 'green', 'zwinkern', 'lachen', null, 'Grüner Bogen, zwinkert'],
  ['kreis', 'red', 'brille', 'bart', 'zylinder', 'Roter Kreis mit Zylinder'],
  ['quadrat', 'yellow', 'muede', 'oh', null, 'Gelbes Quadrat, müde'],
  ['dreieck', 'green', 'punkte', 'lachen', null, 'Grünes Dreieck, lacht'],
  ['bogen', 'blue', 'punkte', 'lachen', 'krone', 'Blauer Bogen mit Krone'],
  ['kreis', 'blue', 'zwinkern', 'schief', null, 'Blauer Kreis, zwinkert'],
  ['quadrat', 'red', 'punkte', 'bart', 'party', 'Rotes Quadrat mit Partyhut'],
  ['bogen', 'yellow', 'brille', 'lachen', null, 'Gelber Bogen mit Brille'],
  ['kreis', 'green', 'muede', 'schief', 'krone', 'Grüner Kreis mit Krone'],
];
export const AVATARS = FACES.map((f) => f[5]);

export function avatar(index) {
  const [head, color, eyes, mouth, hat] = FACES[index] ?? FACES[0];
  return html`<svg class="face face--${color}" viewBox="0 0 64 64" aria-hidden="true"><g class="face-head">${HEADS[head]}</g>${hat && HATS[hat]}<g class="face-ink">${EYES[eyes]}${MOUTHS[mouth]}</g></svg>`;
}

/** Bild eines Spielers: Foto, sonst Avatar. Der Name steht immer daneben, darum ohne Alternativtext. */
export const picture = (p) => (p.image ? html`<img class="face" src="/mit/bild/${p.image}" alt="">` : avatar(p.avatar));

export const chip = (p, extra = '') => html`<span class="chip">${picture(p)}<span class="chip-name">${p.name}</span>${extra}</span>`;

/** Von wem die Frage kommt, am Handy. */
export const from = ({ author }, what = t('Frage von')) => html`<p class="from"><span>${what}</span> ${chip(author)}</p>`;

const SHAPES = [html`<path d="M12 3 22 21H2z"/>`, html`<path d="M3 3h18v18H3z"/>`, html`<circle cx="12" cy="12" r="10"/>`, html`<path d="m12 1 11 11-11 11L1 12z"/>`];
/** Zeichen der vier Antworten, am Bildschirm und am Handy gleich. */
/** Die vier Teams heißen wie ihre Farbe, in der Reihenfolge der Flächen `option--0` bis `option--3`. */
export const teamName = (team) => `Team ${t(['Rot', 'Blau', 'Gelb', 'Grün'][team])}`;

export const shape = (i) => html`<svg class="shape" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">${SHAPES[i]}</svg>`;
