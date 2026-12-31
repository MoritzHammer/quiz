// Der große Bildschirm. Der Server gibt den Stand vor, hier wird er gezeichnet und weitergeschaltet.
import { api } from '/kit/js/api.js';
import { $, render } from '/kit/js/dom.js';
import { banner } from '/kit/js/shell.js';
import { toast } from '/kit/js/ui.js';
import { live, painter, serverNow, stayAwake, timing } from '/mit/live.js';
import { newYear } from '/mit/countdown.js';
import { archiveLink } from './archiv.js';
import { openMenu, recapList } from './leitung.js';
import { pickCategories, share } from '/mit/steuern.js';
import { pauseView, phases } from './phasen.js';
import { isLoud, play, setLoud, unlock } from './ton.js';
import { showLook } from '/mit/look.js';
import { quizName, showName } from '/mit/name.js';
import { here, setCode } from '/mit/platz.js';
import { dealer } from './verdonnert.js';
import { flyer } from '/mit/reaktion.js';
import { confirmDialog, html, setLang, t } from '/mit/sprache.js';
import { setDry } from '/mit/worte.js';

const phase = ({ phase: now, players, written }) => {
  const people = `${players} dabei`;
  if (now === 'lobby') return written ? `${people}, ${written} mit dem Schreiben fertig` : people;
  return now === 'ende' ? `${people}, beendet` : `${people}, läuft gerade`;
};
const stageLink = (code) => `#/?code=${encodeURIComponent(code)}`;

/** Kategorien für diesen Anlass: Seine eigenen und die passenden Karten sind ausgewählt. */
const fitting = ({ own, categories }, all) => [
  ...own.filter((o) => !all.some((c) => c.title === o.title)).map((o) => ({ ...o, chosen: true })),
  ...all.map((c) => ({ ...c, chosen: categories.includes(c.title) || own.some((o) => o.title === c.title) })),
];

function occasionField(root, occasions) {
  const select = $('#quiz-for', root);
  render(select, html`<option value="">Ohne besonderen Anlass</option>${occasions.map((o) => html`<option value="${o.key}">${o.label}</option>`)}`);
  const before = select.dataset.chosen ?? (new Date().getMonth() === 11 ? 'silvester' : '');
  if (occasions.some((o) => o.key === before)) select.value = before;
  select.onchange = () => {
    select.dataset.chosen = select.value;
    const o = occasions.find((x) => x.key === select.value);
    $('#quiz-name', root).placeholder = o?.quiz ?? 'Quiz';
    $('[data-about]', root).textContent = !o ? 'Mit den Kategorien vom letzten Mal.' : `Mit passenden Kategorien${o.dry ? ', ohne Trinken und mit mehr Zeit zum Antworten' : ''}${o.countdown ? ' und Countdown um Mitternacht' : ''}.`;
  };
  select.onchange();
  $('[data-open]', root).disabled = false;
}

/** Startseite ohne laufendes Quiz oder mit mehreren: offene auswählen, ein neues eröffnen. */
async function overview({ root, signal }, games) {
  setLang('de');
  showName('');
  showLook();
  render(root, html`${games.length ? html`<section class="start stack stack--tight"><h1 class="section-title">Deine Quizze</h1><ul class="list">${games.map((g) => html`<li><a class="list-row" href="${stageLink(g.code)}"><span class="grow card-main"><span class="list-row-title">${quizName(g.name)}</span><span class="meta-label">${phase(g)}</span></span><span class="badge">${g.code}</span></a></li>`)}</ul></section>` : ''}
    <div class="state-box start"><h${games.length ? 2 : 1} class="section-title">Neues Spiel</h${games.length ? 2 : 1}>
    <p class="body-copy">Alle scannen den QR-Code, denken sich Fragen und Strafen aus, und dann wird getippt. Wer falsch liegt, bekommt Wahrheit oder Pflicht, oder trinkt.</p>
    <div class="field"><label for="quiz-name">Name (freiwillig)</label><input class="input" id="quiz-name" maxlength="30" autocomplete="off" placeholder="Quiz"></div>
    <div class="field"><label for="quiz-for">Anlass</label><select class="select" id="quiz-for"></select><p class="hint" data-about></p></div>
    <div class="field"><label for="quiz-lang">Sprache</label><select class="select" id="quiz-lang"><option value="de">Deutsch</option><option value="en">Englisch</option></select><p class="hint">Gilt für alle Handys und den großen Bildschirm. Menü und Einstellungen bleiben deutsch.</p></div>
    <button type="button" class="btn btn--primary" data-open disabled>Kategorien aussuchen</button></div><div data-archive-link></div><div data-recaps></div>`);
  archiveLink($('[data-archive-link]', root), signal, (code) => { location.hash = stageLink(code); });
  recapList($('[data-recaps]', root), signal);
  // Jede Sprache bringt eigene Kategorien und Anlässe mit.
  const lang = $('#quiz-lang', root);
  let choice;
  const load = async () => {
    $('[data-open]', root).disabled = true;
    const wanted = lang.value;
    const loaded = await api.get(`/api/auswahl?lang=${wanted}`, { signal });
    if (wanted !== lang.value) return;
    choice = loaded;
    occasionField(root, choice.occasions);
  };
  lang.addEventListener('change', () => load().catch((err) => { if (err.name !== 'AbortError') toast(err.message, { kind: 'error' }); }));
  await load();
  $('[data-open]', root).addEventListener('click', () => {
    const { categories: all, occasions } = choice;
    if (!all.length) { toast('Es gibt keine Kategorien. Leg unter Karten mindestens eine an.', { kind: 'error' }); return; }
    const chosen = occasions.find((o) => o.key === $('#quiz-for', root).value);
    pickCategories(chosen ? fitting(chosen, all) : all, 'Spiel eröffnen', async (categories) => {
      const { code } = await api.post('/api/spiel', { name: $('#quiz-name', root).value, midnight: newYear(), occasion: chosen?.key ?? '', lang: lang.value, categories });
      location.hash = stageLink(code);
    });
  });
}

/** Gibt es genau ein Quiz, geht es ohne Umweg dorthin. */
export async function gameView(ctx) {
  const { game, games } = await api.get('/api/spiel', { signal: ctx.signal });
  const wanted = ctx.query.get('code');
  const open = wanted ? games.find((g) => g.code === wanted) : !ctx.query.has('alle') && game;
  if (!open) { await overview(ctx, games); return; }
  setCode(open.code);
  stage(ctx, () => { location.hash = '#/?alle=1'; });
}

function stage({ root, signal }, onGone) {
  const stop = new AbortController();
  signal.addEventListener('abort', () => stop.abort());
  let state = null;
  let counts = null;
  render(root, html`<div class="stage"><div class="stage-body" data-body></div><div class="stage-bar">
    <button type="button" class="btn" data-menu>Menü</button><span class="stage-name" data-name></span>
    <button type="button" class="btn stage-back" data-back hidden></button>
    <button type="button" class="btn btn--primary stage-next" data-next></button></div></div>`);
  const [body, next, back] = ['[data-body]', '[data-next]', '[data-back]'].map((sel) => $(sel, root));
  const paint = painter(body);
  const fly = flyer($('.stage', root));
  const showDeal = dealer($('.stage', root));
  stayAwake(stop.signal);
  unlock(stop.signal);

  const view = (s) => (s.paused ? pauseView(s) : phases[s.phase](s));
  const show = (s) => {
    state = s;
    setLang(s.lang);
    $('[data-menu]', root).textContent = t('Menü');
    setDry(s.rules.dry);
    showName(s.name);
    showLook(s);
    // In der Lobby steht der Name groß oben, danach klein neben dem Menü.
    render($('[data-name]', root), s.phase === 'lobby' ? html`` : html`${s.logo ? html`<img src="/mit/bild/${s.logo}" alt="">` : ''}<span>${s.name}</span>`);
    const { page, parts, more = '', next: label, disabled = false, quiet = false, after, update } = view(s);
    // Nach einer Pause hat die Frage neue Zeiten und wird neu gezeichnet.
    if (paint([s.step, more, s.paused?.at, s.paused?.until, timing(s)].join('|'), page, parts)) {
      // Wer zurückgeht, landet auf der letzten Karte, nicht wieder ganz vorn.
      if (s.landed) turns().forEach((card, i, all) => { card.hidden = i < all.length - 1; });
      after?.(body);
      scrollTo(0, 0);
    }
    update?.(body);
    // Während einer Frage soll nichts vom Lesen ablenken.
    fly(s.reactions ?? [], s.players, s.phase === 'frage');
    next.hidden = !label;
    next.textContent = label ?? '';
    next.disabled = disabled;
    next.classList.toggle('btn--primary', !quiet);
    // Das Admin-Handy blättert hier, denn nur der Bildschirm weiß, bei welcher Regel oder welchem Preis er ist. Was vor dem Öffnen war, zählt nicht.
    showDeal(s);
    const was = counts;
    counts = { pressed: s.pressed, pulled: s.pulled, sound: s.sound };
    if (was && s.sound > was.sound) { setLoud(!isLoud()); toast(isLoud() ? t('Ton an') : t('Ton aus')); }
    if (was && s.pressed > was.pressed) send(forward);
    if (was && s.pulled > was.pulled) send(backward);
    showBack();
  };
  const send = async (work) => { try { await work(); } catch (err) { toast(t(err.message), { kind: 'error' }); } };

  const turns = () => [...body.querySelectorAll('[data-turn]')];
  /** Regeln und Preise kommen einzeln, damit man sie vorlesen kann. Sagt, ob es in dieser Richtung noch eine Karte gab. */
  const flip = (by) => {
    const cards = state.paused ? [] : turns();
    const at = cards.findIndex((card) => !card.hidden);
    if (at < 0 || !cards[at + by]) return false;
    cards[at].hidden = true;
    cards[at + by].hidden = false;
    return true;
  };
  const showBack = () => {
    back.textContent = t('Zurück');
    back.hidden = !state.back && (state.paused || !(turns().findIndex((card) => !card.hidden) > 0));
  };
  const backward = async () => {
    if (flip(-1)) { showBack(); return; }
    if (state.back) await api.post(here('/api/spiel/zurueck'), { step: state.step });
  };

  const forward = async () => {
    if (flip(1)) { if (state.phase === 'preise') play('solution'); showBack(); return; }
    const { step, paused } = state;
    if (paused) {
      const early = paused.until > serverNow() && !paused.trial;
      if (early && !await confirmDialog({ title: t('Countdown abbrechen?'), message: t('Dann zählt das Spiel nicht noch einmal herunter.'), confirmLabel: t('Weiterspielen') })) return;
      await api.post(here('/api/spiel/pause'), { on: false });
      return;
    }
    if (state.phase === 'ende') { await share(`${state.link}/rueckblick.html#${state.recap}`, state.name ? t`„${state.name}“ im Rückblick.` : t('Unser Quiz im Rückblick.')); return; }
    const { ask } = view(state);
    if (!ask || await confirmDialog(ask)) await api.post(here('/api/spiel/weiter'), { step });
  };

  root.addEventListener('click', (e) => {
    const btn = e.target.closest('button');
    if (!btn || !state) return;
    if (btn === next) send(forward);
    if (btn === back) send(backward);
    if (btn.dataset.choose) send(() => api.post(here('/api/spiel/strafe'), { step: state.step, kind: btn.dataset.choose }));
    if (btn.matches('[data-menu]')) openMenu(() => state);
  }, { signal: stop.signal });

  live(here('/api/spiel/live'), {
    signal: stop.signal, onState: show,
    onLost: (on) => { if (on) banner('banner-spiel', html`<span>Verbindung zum Server weg. Ich versuche es weiter.</span>`); else $('#banner-spiel')?.remove(); },
    onGone: () => { stop.abort(); if (!signal.aborted) onGone(); },
  });
  signal.addEventListener('abort', () => $('#banner-spiel')?.remove());
}
