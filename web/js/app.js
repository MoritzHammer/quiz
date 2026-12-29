import { mountUserPill } from '/kit/js/account.js';
import { api } from '/kit/js/api.js';
import { initBackground } from '/kit/js/backgrounds.js';
import { $ } from '/kit/js/dom.js';
import { moreView } from '/kit/js/more.js';
import { initOutbox } from '/kit/js/outbox.js';
import { startRouter } from '/kit/js/router.js';
import { listSource, openSearch, pageSource, searchView } from '/kit/js/search.js';
import { initSetup } from '/kit/js/setup.js';
import { initShell } from '/kit/js/shell.js';
import { initShortcuts } from '/kit/js/shortcuts.js';
import { setupSteps, tourSteps } from './guide.js';
import { showLook } from '/mit/look.js';
import { showName } from '/mit/name.js';
import { cardsView, KINDS, openCard } from './karten.js';
import { settings } from './settings.js';
import { gameView } from './spiel.js';

initShell();
initBackground();
mountUserPill();

// Oben links steht der Name des offenen Spiels, auch auf den anderen Seiten.
api.get('/api/spiel').then(({ game }) => { if (game) { showName(game.name); showLook(game); } }).catch(() => {});

const pages = [
  { path: '/', tab: 'start', title: 'Spiel', view: gameView },
  { path: '/karten', tab: 'karten', title: 'Karten', view: cardsView },
  { path: '/mehr', tab: 'mehr', title: 'Mehr', view: moreView() },
  ...settings,
];
const cards = listSource({
  title: 'Karten',
  load: (opts) => api.get('/api/karten', opts),
  item: (c) => ({ label: c.title, sub: KINDS[c.kind], keywords: c.hint, href: `#/karten?art=${c.kind}&karte=${c.id}` }),
});
const search = { path: '/suche', tab: 'suche', title: 'Suche', view: searchView({ sources: [cards, pageSource(pages)] }) };

const router = startRouter({ appName: 'Quiz', routes: [search, ...pages] });
const add = () => openCard({ onSaved: () => router.reload() });
$('#btn-add').addEventListener('click', add);
initShortcuts([
  { keys: '/', label: 'Suche', run: openSearch, sel: '.nav-tab[data-tab="suche"]' },
  { keys: 'n', label: 'Neue Karte', run: add, sel: '#btn-add' },
  { keys: 'w', label: 'Weiter im Spiel', run: () => $('[data-next]:not(:disabled)')?.click(), sel: '[data-next]' },
  { keys: 'g s', label: 'Spiel', run: () => { location.hash = '#/'; }, sel: '.nav-tab[data-tab="start"]' },
  { keys: 'g k', label: 'Karten', run: () => { location.hash = '#/karten'; }, sel: '.nav-tab[data-tab="karten"]' },
]);
initOutbox();
initSetup({ steps: setupSteps(), tour: tourSteps });
