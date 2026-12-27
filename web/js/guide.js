// Einrichtung und Tour. Nur Inhalt, den Ablauf gibt das Kit vor.
import { html, render } from '/kit/js/dom.js';
import { syncThemeButtons, themeSwitch } from '/kit/js/theme.js';

export const setupSteps = () => [
  {
    title: 'Willkommen',
    render: (host) => {
      render(host, html`<div class="stack"><p class="body-copy">Diese Seite gehört auf den großen Bildschirm, die anderen spielen am Handy mit. Wie soll sie aussehen?</p>${themeSwitch()}</div>`);
      syncThemeButtons();
    },
  },
];

export const tourSteps = [
  { route: '#/', sel: '#main .state-box, #main .stage', title: 'Spiel', text: 'Hier eröffnest du ein Spiel. Alle scannen den QR-Code, denken sich Fragen und Strafen aus, dann geht es los.' },
  { route: '#/karten', sel: '#main .seg-group', title: 'Karten', text: 'Kategorien für die Fragen, dazu Wahrheit und Pflicht als Vorrat, falls den anderen nichts einfällt.' },
  { route: '#/karten', sel: '#btn-add', title: 'Hinzufügen', text: 'Eigene Kategorien und Strafen, passend zu eurer Runde.' },
  { route: '#/settings/werkzeuge', sel: '#sec-papierkorb', title: 'Papierkorb', text: 'Gelöschte Karten bleiben 30 Tage und lassen sich so lange zurückholen.' },
];
