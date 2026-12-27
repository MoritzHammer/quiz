// Die Seite der Mitspieler: beitreten, Fragen schreiben, tippen, Strafe wählen.
import { api } from '/kit/js/api.js';
import { $, html, render } from '/kit/js/dom.js';
import { initTheme } from '/kit/js/theme.js';
import { haptic } from '/kit/js/touch.js';
import { toast } from '/kit/js/ui.js';
import { avatar, AVATARS, picture, shape } from './avatar.js';
import { countdown, live, painter, serverNow } from './live.js';
import { forgetDrafts, writingView } from './schreiben.js';

initTheme();
const root = $('#view-root');
let paint = painter(root);
let stop = null;
let lock = null;

/** Ein Druck, eine Anfrage: Der Knopf bleibt bis zur Antwort gesperrt. */
async function send(btn, work) {
  if (btn) btn.disabled = true;
  try { await work(); haptic('success'); return true; } catch (err) {
    toast(err.message, { kind: 'error' });
    haptic('error');
    return false;
  } finally { if (btn) btn.disabled = false; }
}

/** Quadrat aus der Mitte, 400 px. Spart Datenvolumen, und das Original verlässt das Handy nie. */
async function shrink(file) {
  const img = Object.assign(new Image(), { src: URL.createObjectURL(file) });
  try {
    await img.decode();
    const side = Math.min(img.naturalWidth, img.naturalHeight);
    const canvas = Object.assign(document.createElement('canvas'), { width: 400, height: 400 });
    canvas.getContext('2d').drawImage(img, (img.naturalWidth - side) / 2, (img.naturalHeight - side) / 2, side, side, 0, 0, 400, 400);
    return await new Promise((done) => { canvas.toBlob(done, 'image/jpeg', 0.85); });
  } catch {
    throw new Error('Dieses Bild lässt sich nicht lesen. Nimm ein anderes.');
  } finally { URL.revokeObjectURL(img.src); }
}

function joinView() {
  stop?.abort();
  paint = painter(root);
  render($('[data-me]'), html``);
  const code = location.hash.slice(1).replace(/[^a-z]/gi, '').slice(0, 4).toUpperCase();
  let face = Math.floor(Math.random() * AVATARS.length);
  let alcohol = false;
  let photo = null;
  render(root, html`
    <form class="stack">
      <h1 class="section-title">Mitspielen</h1>
      ${code ? '' : html`<div class="field"><label for="code">Code vom Bildschirm</label><input class="input code-input" id="code" required minlength="4" maxlength="4" autocomplete="off" autocapitalize="characters"></div>`}
      <div class="field"><label for="name">Dein Name</label><input class="input" id="name" required maxlength="16" autocomplete="given-name"></div>
      <fieldset class="field"><legend>Dein Bild</legend>
        <div class="faces">${AVATARS.map((label, i) => html`<button type="button" data-face="${i}" aria-label="${label}" title="${label}" aria-pressed="${i === face}">${avatar(i)}</button>`)}</div>
        <div class="row" data-photo></div>
      </fieldset>
      <input type="file" accept="image/*" id="photo" hidden>
      <fieldset class="field"><legend>Wenn du trinken musst</legend>
        <div class="seg-group is-wide"><button type="button" data-alcohol="0" aria-pressed="true">Ohne Alkohol</button><button type="button" data-alcohol="1" aria-pressed="false">Mit Alkohol</button></div>
      </fieldset>
      <button class="btn btn--primary is-big">Mitspielen</button>
    </form>`);
  const drawPhoto = () => render($('[data-photo]', root), html`
    ${photo ? html`<img class="face" src="${photo.url}" alt="Dein Foto">` : ''}<button type="button" class="btn" data-pick>${photo ? 'Anderes Foto' : 'Lieber ein eigenes Foto'}</button>`);
  drawPhoto();
  const pressed = (sel, match) => { for (const b of root.querySelectorAll(sel)) b.setAttribute('aria-pressed', String(match(b))); };
  $('form', root).addEventListener('click', (e) => {
    const btn = e.target.closest('button');
    if (btn?.dataset.face) { face = Number(btn.dataset.face); photo = null; pressed('[data-face]', (b) => b === btn); drawPhoto(); }
    if (btn?.dataset.alcohol) { alcohol = btn.dataset.alcohol === '1'; pressed('[data-alcohol]', (b) => b === btn); }
    if (btn?.matches('[data-pick]')) $('#photo', root).click();
  });
  $('#photo', root).addEventListener('change', async (e) => {
    const [file] = e.target.files;
    if (!file) return;
    try {
      const blob = await shrink(file);
      photo = { blob, url: await new Promise((done) => { const r = new FileReader(); r.onload = () => done(r.result); r.readAsDataURL(blob); }) };
      pressed('[data-face]', () => false);
      drawPhoto();
    } catch (err) { toast(err.message, { kind: 'error' }); }
  });
  $('form', root).addEventListener('submit', async (e) => {
    e.preventDefault();
    const joined = await send(e.submitter, () => api.post('/mit/api/beitreten', { code: code || $('#code', root).value, name: $('#name', root).value, avatar: face, alcohol }));
    if (!joined) return;
    forgetDrafts();
    // Klappt nur das Foto nicht, spielt man mit dem Avatar.
    if (photo) await api.post('/mit/api/bild', photo.blob).catch((err) => toast(err.message, { kind: 'error' }));
    play();
  });
}

const waiting = (title, text) => html`<div class="stack center"><h1 class="section-title">${title}</h1><p class="body-copy">${text}</p></div>`;
const sipsText = (n) => `${n} ${n === 1 ? 'Schluck' : 'Schlucke'}`;

const views = {
  lobby: (s) => ({
    page: () => html`<div class="stack center"><span class="big-face">${picture(s.me)}</span><h1 class="section-title">Du bist dabei, ${s.me.name}</h1><p class="body-copy">Gleich denkst du dir Fragen und Strafen aus. Es geht los, sobald alle da sind.</p></div>`,
    more: s.me.image,
  }),
  erklaerung: () => ({ page: () => waiting('Kurz zuhören', 'Auf dem großen Bildschirm steht, wie es geht.') }),
  kategorie: (s) => ({ page: () => waiting(s.category, 'Neue Kategorie. Schau auf den großen Bildschirm.') }),
  frage: (s) => ({
    page: () => (s.question.mine
      ? waiting('Deine Frage', 'Die anderen tippen gerade. Lass dir nichts anmerken.')
      : html`<div class="stack">
          <div class="timer" data-timer><span class="big-number" data-seconds></span><div class="timer-bar"><span></span></div></div>
          <h1 class="serif-heading">${s.question.title}</h1>
          <div class="answers" data-part="answers"></div>
        </div>`),
    parts: s.question.mine ? {} : { answers: html`${s.question.options.map((o, i) => html`<button type="button" class="option option--${i} ${s.me.answer === i ? 'is-mine' : ''}" data-answer="${i}" disabled>${shape(i)}<span>${o}</span></button>`)}` },
    after: (fresh) => {
      if (s.question.mine) return;
      const unlock = () => { for (const b of root.querySelectorAll('[data-answer]')) b.disabled = s.me.answer !== null; };
      if (fresh) countdown($('[data-timer]', root), s, unlock);
      else if (s.me.answer === null && serverNow() >= s.opens_at) unlock();
    },
  }),
  ergebnis: (s) => ({
    page: () => {
      const kind = s.question.mine ? 'calm' : s.me.right ? 'right' : 'wrong';
      const title = { calm: 'Deine Frage', right: 'Richtig', wrong: 'Falsch' }[kind];
      return html`<div class="stack">
        <div class="verdict verdict--${kind} stack stack--tight center"><h1 class="section-title">${title}</h1>${s.me.gained ? html`<p class="panel-title">+${s.me.gained} Punkte</p>` : ''}${s.question.mine && !s.me.gained ? html`<p>Zu leicht oder zu schwer, dafür gibt es keine Punkte.</p>` : ''}</div>
        <p class="body-copy">Richtig war: <strong>${s.question.solution}</strong></p>
        ${s.me.sips_now ? html`<div class="alert-box"><strong>Trink ${sipsText(s.me.sips_now)}${s.me.alcohol ? '' : ', ohne Alkohol'}</strong></div>` : ''}
        ${s.me.waiting === null ? '' : html`<div class="alert-box"><strong>Du bekommst eine Strafe</strong><span>${s.me.waiting ? `Vor dir ${s.me.waiting === 1 ? 'ist noch einer' : `sind noch ${s.me.waiting}`} dran.` : 'Du bist als Erstes dran.'}</span></div>`}
      </div>`;
    },
  }),
  strafe: (s) => {
    const { victim } = s;
    if (!victim.me) return { page: () => waiting(`${victim.name} ist dran`, s.me.waiting ? 'Du kommst auch noch.' : 'Schau auf den großen Bildschirm.') };
    const choice = victim.choice;
    return {
      more: choice?.kind,
      page: () => (choice ? html`<div class="stack">
          <h1 class="section-title">${{ wahrheit: 'Wahrheit', pflicht: 'Pflicht', trinken: 'Trinken' }[choice.kind]}</h1>
          <p class="dare-text">${choice.kind === 'trinken' ? `${sipsText(s.sips)}${s.me.alcohol ? '' : ', natürlich ohne Alkohol'}. Prost!` : choice.text}</p>
          <button type="button" class="btn btn--primary is-big" data-done>Erledigt</button>
          ${choice.kind === 'trinken' ? '' : html`<button type="button" class="btn is-big" data-choose="trinken">Lieber ${sipsText(s.sips)} trinken</button>`}
        </div>` : html`<div class="stack">
          <h1 class="section-title">Du bist dran</h1>
          <p class="body-copy">Für Wahrheit oder Pflicht gibt es 200 Punkte.</p>
          <button type="button" class="option option--1" data-choose="wahrheit"><span>Wahrheit</span></button>
          <button type="button" class="option option--0" data-choose="pflicht"><span>Pflicht</span></button>
          <button type="button" class="option option--2" data-choose="trinken"><span>${sipsText(s.sips)} trinken</span></button>
        </div>`),
      after: (fresh) => { if (fresh && !choice) haptic('press'); },
    };
  },
  rangliste: (s) => ({
    page: () => html`<div class="stack center"><span class="big-face">${picture(s.me)}</span><h1 class="section-title">Platz ${s.me.rank} von ${s.me.of}</h1><p class="panel-title">${s.me.score} Punkte</p>${s.water ? html`<p class="body-copy">Zeit für ein Glas Wasser.</p>` : ''}</div>`,
  }),
  ende: (s) => ({
    page: () => html`<div class="stack center"><span class="big-face">${picture(s.me)}</span><h1 class="section-title">Das war es, ${s.me.name}</h1><p class="body-copy">Dein Platz kommt auf dem großen Bildschirm. Danke fürs Mitspielen und einen guten Rutsch!</p></div>`,
  }),
};

let state = null;
root.addEventListener('click', (e) => {
  const btn = e.target.closest('button');
  if (!btn || !state) return;
  const { step } = state;
  if (btn.dataset.answer) send(btn, () => api.post('/mit/api/antwort', { step, value: Number(btn.dataset.answer) }));
  if (btn.dataset.choose) send(btn, () => api.post('/mit/api/strafe', { step, kind: btn.dataset.choose }));
  if (btn.matches('[data-done]')) send(btn, () => api.post('/mit/api/erledigt', { step }));
});

function show(s) {
  const moved = state?.step !== s.step;
  state = s;
  render($('[data-me]'), html`<strong>${s.me.score} Punkte</strong>`);
  if (s.phase === 'schreiben') { writingView({ root, state: s, moved, send }); paint = painter(root); return; }
  const { page, parts, after, more = '' } = views[s.phase](s);
  const fresh = paint(`${s.step}|${more}`, page, parts);
  after?.(fresh);
  if (moved) scrollTo(0, 0);
}

/** Solange gespielt wird, soll das Handy nicht einschlafen. Geht nur über https, sonst eben nicht. */
async function stayAwake() {
  try { if (!document.hidden) lock = await navigator.wakeLock?.request('screen'); } catch { lock = null; }
}
document.addEventListener('visibilitychange', () => { if (!document.hidden && state) stayAwake(); });

function lost(on) {
  $('.banner')?.remove();
  if (!on) return;
  const el = Object.assign(document.createElement('div'), { className: 'banner' });
  el.setAttribute('role', 'status');
  render(el, html`<div class="wrap">Verbindung weg. Ich versuche es weiter.</div>`);
  $('.site-header').after(el);
}

function play() {
  stop?.abort();
  stop = new AbortController();
  paint = painter(root);
  state = null;
  if (!lock) stayAwake();
  live('/mit/api/live', { signal: stop.signal, onState: show, onLost: lost, onGone: () => { state = null; joinView(); } });
}

async function start() {
  try {
    const { code } = await api.get('/mit/api/ich');
    const wanted = location.hash.slice(1).toUpperCase();
    // Neuer QR-Code, neues Spiel: Dann zählt der alte Platz nicht mehr.
    if (code && (!wanted || wanted === code)) play(); else joinView();
  } catch (err) {
    render(root, html`<div class="alert-box" role="alert"><h1 class="panel-title">Keine Verbindung</h1><span>${err.message}</span><button type="button" class="btn" data-again>Noch einmal versuchen</button></div>`);
    $('[data-again]', root).addEventListener('click', start);
  }
}
addEventListener('hashchange', start);
start();
