// Der große Bildschirm. Der Server gibt den Stand vor, hier wird er gezeichnet und weitergeschaltet.
import { api } from '/kit/js/api.js';
import { $, html, render } from '/kit/js/dom.js';
import { banner } from '/kit/js/shell.js';
import { confirmDialog, toast } from '/kit/js/ui.js';
import { live, painter, serverNow, stayAwake } from '/mit/live.js';
import { openMenu, pickCategories, recapList, share } from './leitung.js';
import { pauseView, phases } from './phasen.js';
import { play, unlock } from './ton.js';
import { quizName, showName } from '/mit/name.js';
import { here, setCode } from '/mit/platz.js';
import { flyer } from '/mit/reaktion.js';

/** Der nächste Jahreswechsel, hier in der Zeitzone des Bildschirms. */
const newYear = () => new Date(new Date().getFullYear() + 1, 0, 1).getTime();

const phase = ({ phase: now, players, written }) => {
  const people = `${players} dabei`;
  if (now === 'lobby') return written ? `${people}, ${written} mit dem Schreiben fertig` : people;
  return now === 'ende' ? `${people}, beendet` : `${people}, läuft gerade`;
};
const stageLink = (code) => `#/?code=${encodeURIComponent(code)}`;

/** Startseite ohne laufendes Quiz oder mit mehreren: offene auswählen, ein neues eröffnen. */
function overview({ root, signal }, games) {
  showName('');
  render(root, html`${games.length ? html`<section class="start stack stack--tight"><h1 class="section-title">Deine Quizze</h1><ul class="list">${games.map((g) => html`<li><a class="list-row" href="${stageLink(g.code)}"><span class="grow card-main"><span class="list-row-title">${quizName(g.name)}</span><span class="meta-label">${phase(g)}</span></span><span class="badge">${g.code}</span></a></li>`)}</ul></section>` : ''}
    <div class="state-box start"><h${games.length ? 2 : 1} class="section-title">Neues Spiel</h${games.length ? 2 : 1}>
    <p class="body-copy">Alle scannen den QR-Code, denken sich Fragen und Strafen aus, und dann wird getippt. Wer falsch liegt, bekommt Wahrheit oder Pflicht, oder trinkt.</p>
    <div class="field"><label for="quiz-name">Name (freiwillig)</label><input class="input" id="quiz-name" maxlength="30" autocomplete="off" placeholder="Quiz"></div>
    <button type="button" class="btn btn--primary" data-open>Kategorien aussuchen</button></div><div data-recaps></div>`);
  recapList($('[data-recaps]', root), signal);
  $('[data-open]', root).addEventListener('click', async (e) => {
    e.target.disabled = true;
    try {
      const all = (await api.get('/api/karten', { signal })).filter((c) => c.kind === 'kategorie');
      if (!all.length) throw new Error('Es gibt keine Kategorien. Leg unter Karten mindestens eine an.');
      pickCategories(all, 'Spiel eröffnen', async (categories) => {
        const { code } = await api.post('/api/spiel', { name: $('#quiz-name', root).value, midnight: newYear(), categories });
        location.hash = stageLink(code);
      });
    } catch (err) { if (err.name !== 'AbortError') toast(err.message, { kind: 'error' }); } finally { e.target.disabled = false; }
  });
}

/** Gibt es genau ein Quiz, geht es ohne Umweg dorthin. */
export async function gameView(ctx) {
  const { game, games } = await api.get('/api/spiel', { signal: ctx.signal });
  const wanted = ctx.query.get('code');
  const open = wanted ? games.find((g) => g.code === wanted) : !ctx.query.has('alle') && game;
  if (!open) { overview(ctx, games); return; }
  setCode(open.code);
  stage(ctx, () => { location.hash = '#/?alle=1'; });
}

function stage({ root, signal }, onGone) {
  const stop = new AbortController();
  signal.addEventListener('abort', () => stop.abort());
  let state = null;
  render(root, html`<div class="stage"><div class="stage-body" data-body></div><div class="stage-bar">
    <button type="button" class="btn" data-menu>Menü</button><span class="stage-name" data-name></span>
    <button type="button" class="btn btn--primary stage-next" data-next></button></div></div>`);
  const [body, next] = ['[data-body]', '[data-next]'].map((sel) => $(sel, root));
  const paint = painter(body);
  const fly = flyer($('.stage', root));
  stayAwake(stop.signal);
  unlock(stop.signal);

  const view = (s) => (s.paused ? pauseView(s) : phases[s.phase](s));
  const show = (s) => {
    state = s;
    showName(s.name);
    // In der Lobby steht der Name groß oben, danach klein neben dem Menü.
    $('[data-name]', root).textContent = s.phase === 'lobby' ? '' : s.name;
    const { page, parts, more = '', next: label, disabled = false, quiet = false, after, update } = view(s);
    // Nach einer Pause hat die Frage neue Zeiten und wird neu gezeichnet.
    if (paint([s.step, more, s.paused?.at, s.paused?.until, s.ends_at].join('|'), page, parts)) { after?.(body); scrollTo(0, 0); }
    update?.(body);
    // Während einer Frage soll nichts vom Lesen ablenken.
    fly(s.reactions ?? [], s.players, s.phase === 'frage');
    next.hidden = !label;
    next.textContent = label ?? '';
    next.disabled = disabled;
    next.classList.toggle('btn--primary', !quiet);
  };
  const send = async (work) => { try { await work(); } catch (err) { toast(err.message, { kind: 'error' }); } };

  const forward = async () => {
    // Regeln und Preise kommen einzeln, damit man sie vorlesen kann.
    const turn = $('[data-turn]:not([hidden])', body);
    if (!state.paused && turn?.nextElementSibling) { turn.hidden = true; turn.nextElementSibling.hidden = false; if (state.phase === 'preise') play('solution'); return; }
    const { step, paused } = state;
    if (paused) {
      const early = paused.until > serverNow() && !paused.trial;
      if (early && !await confirmDialog({ title: 'Countdown abbrechen?', message: 'Dann zählt das Spiel nicht noch einmal bis Mitternacht herunter.', confirmLabel: 'Weiterspielen' })) return;
      await api.post(here('/api/spiel/pause'), { on: false });
      return;
    }
    if (state.phase === 'ende') { await share(`${state.link}/rueckblick.html#${state.recap}`, state.name ? `„${state.name}“ im Rückblick.` : 'Unser Quiz im Rückblick.'); return; }
    const { ask } = view(state);
    if (!ask || await confirmDialog(ask)) await api.post(here('/api/spiel/weiter'), { step });
  };

  root.addEventListener('click', (e) => {
    const btn = e.target.closest('button');
    if (!btn || !state) return;
    if (btn === next) send(forward);
    if (btn.dataset.choose) send(() => api.post(here('/api/spiel/strafe'), { step: state.step, kind: btn.dataset.choose }));
    if (btn.matches('[data-menu]')) openMenu(state);
  }, { signal: stop.signal });

  live(here('/api/spiel/live'), {
    signal: stop.signal, onState: show,
    onLost: (on) => { if (on) banner('banner-spiel', html`<span>Verbindung zum Server weg. Ich versuche es weiter.</span>`); else $('#banner-spiel')?.remove(); },
    onGone: () => { stop.abort(); if (!signal.aborted) onGone(); },
  });
  signal.addEventListener('abort', () => $('#banner-spiel')?.remove());
}
