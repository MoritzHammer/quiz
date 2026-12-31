// Die Seite der Mitspieler: beitreten, Fragen schreiben, tippen, Strafe wählen.
import { api } from '/kit/js/api.js';
import { $, render } from '/kit/js/dom.js';
import { initTheme } from '/kit/js/theme.js';
import { haptic } from '/kit/js/touch.js';
import { toast } from '/kit/js/ui.js';
import { choices, picked, togglePick } from './antworten.js';
import { AVATARS, chip, from as fromAuthor, picture, teamName } from './avatar.js';
import { adminBar } from './admin.js';
import { badge, faceButtons, openPicture, pickedPhoto } from './bild.js';
import { duelView } from './duell.js';
import { about, explainOnce, helpButton } from './erklaerung.js';
import { countdown, live, painter, serverNow, stayAwake, timing, untilMidnight } from './live.js';
import { ballot, pollResult } from './abstimmung.js';
import { showLook } from './look.js';
import { showName } from './name.js';
import { reactionBar } from './reaktion.js';
import { betResult, groupViews, proofButton, sendProof } from './runde.js';
import { headlineViews } from './schlagzeile.js';
import { forgetDrafts, writingView } from './schreiben.js';
import { here, setCode } from './platz.js';
import { either, partnerName, setDry, sipsText } from './worte.js';
import { confirmDialog, html, locale, setLang, t } from './sprache.js';

initTheme();
const root = $('#view-root');
let paint = painter(root);
const paintMe = badge($('[data-me]'));
let stop = null;

/** Ein Druck, eine Anfrage: Der Knopf bleibt bis zur Antwort gesperrt. */
async function send(btn, work) {
  if (btn) btn.disabled = true;
  try { await work(); haptic('success'); return true; } catch (err) {
    toast(t(err.message), { kind: 'error' });
    haptic('error');
    return false;
  } finally { if (btn) btn.disabled = false; }
}

/** Schon dabei? Zeigt alle Namen im Spiel. Ist einer noch an einem anderen Gerät verbunden, übernimmt dieses hier. */
async function showSeats(code) {
  const seats = await api.get(`/mit/api/plaetze?code=${encodeURIComponent(code)}`);
  const el = $('[data-seats]', root);
  if (!el) return;
  render(el, seats.length ? html`<section class="stack stack--tight"><h2 class="panel-title">Wer bist du?</h2><p class="body-copy">Tippe auf deinen Namen. Deine Fragen und Punkte sind noch da.</p>
    <div class="seats">${seats.map((p) => html`<button type="button" class="btn" data-seat="${p.id}">${chip(p)}</button>`)}</div></section>`
    : html`<p class="body-copy">In diesem Spiel ist noch niemand dabei. Stimmt der Code?</p>`);
  el.onclick = async (e) => {
    const btn = e.target.closest('[data-seat]');
    if (!btn) return;
    const seat = seats.find((p) => p.id === Number(btn.dataset.seat));
    const message = seat.online ? t('Dieser Name ist gerade an einem anderen Gerät verbunden. Machst du hier weiter, fliegt das andere raus.') : t('Dann spielst du hier mit deinen Fragen und Punkten weiter.');
    if (!await confirmDialog({ title: t`Bist du ${seat.name}?`, message, confirmLabel: t('Ja, weiterspielen') })) return;
    if (await send(btn, () => api.post('/mit/api/zurueck', { code, id: seat.id, replace: true }))) play(code.trim().toUpperCase());
  };
}

const linkCode = () => location.hash.slice(1).replace(/[^a-z]/gi, '').slice(0, 4).toUpperCase();

let visit = 0;
async function joinView() {
  stop?.abort();
  paint = painter(root);
  paintMe(html``);
  for (const el of document.querySelectorAll('[data-rule], [data-mate], [data-react], [data-admin], [data-deal]')) el.hidden = true;
  const code = linkCode();
  const mine = ++visit;
  const quiz = about(code);
  // Bei schlechtem Netz lieber auf Deutsch anfangen als gar nicht.
  const known = await Promise.race([quiz, new Promise((done) => { setTimeout(done, 3000); })]);
  // Inzwischen kann ein anderer Code dastehen oder der Platz gefunden sein.
  if (mine !== visit || state) return;
  setLang(known?.lang);
  showName(known?.name, t('Mitspielen'));
  showLook(known ?? {});
  explainOnce(quiz);
  let face = Math.floor(Math.random() * AVATARS.length);
  let alcohol = false;
  let photo = null;
  render(root, html`
    <form class="stack">
      <h1 class="section-title">Mitspielen</h1>
      ${code ? '' : html`<div class="field"><label for="code">Code vom Bildschirm</label><input class="input code-input" id="code" required minlength="4" maxlength="4" autocomplete="off" autocapitalize="characters"></div>`}
      <button type="button" class="btn is-big" data-back>Ich bin schon dabei</button>
      <div data-seats></div>
      <div class="field"><label for="name">Dein Name</label><input class="input" id="name" required maxlength="16" autocomplete="given-name"></div>
      <fieldset class="field"><legend>Dein Bild</legend>
        ${faceButtons(face)}
        <div class="row" data-photo></div>
      </fieldset>
      <input type="file" accept="image/*" id="photo" hidden>
      <fieldset class="field" data-drinks><legend>Wenn du trinken musst</legend>
        <div class="seg-group is-wide"><button type="button" data-alcohol="0" aria-pressed="true">Ohne Alkohol</button><button type="button" data-alcohol="1" aria-pressed="false">Mit Alkohol</button></div>
        <p class="hint">Ohne Alkohol bekommst du stattdessen eine kleine Aufgabe.</p>
      </fieldset>
      <button class="btn btn--primary is-big">Mitspielen</button>
    </form>`);
  // In einem Quiz ohne Trinken gibt es nichts zu wählen.
  $('[data-drinks]', root).hidden = Boolean(known?.dry);
  const typed = () => code || $('#code', root).value;
  const drawPhoto = () => render($('[data-photo]', root), html`
    ${photo ? html`<img class="face" src="${photo.url}" alt="Dein Foto">` : ''}<button type="button" class="btn" data-pick>${photo ? t('Anderes Foto') : t('Lieber ein eigenes Foto')}</button>`);
  drawPhoto();
  const pressed = (sel, match) => { for (const b of root.querySelectorAll(sel)) b.setAttribute('aria-pressed', String(match(b))); };
  $('form', root).addEventListener('click', (e) => {
    const btn = e.target.closest('button');
    if (btn?.dataset.face) { face = Number(btn.dataset.face); photo = null; pressed('[data-face]', (b) => b === btn); drawPhoto(); }
    if (btn?.dataset.alcohol) { alcohol = btn.dataset.alcohol === '1'; pressed('[data-alcohol]', (b) => b === btn); }
    if (btn?.matches('[data-back]')) {
      const input = $('#code', root);
      if (!input || input.reportValidity()) send(btn, () => showSeats(typed()));
    }
    if (btn?.matches('[data-pick]')) $('#photo', root).click();
  });
  $('#photo', root).addEventListener('change', async (e) => {
    const blob = await pickedPhoto(e.target);
    if (!blob) return;
    photo = { blob, url: await new Promise((done) => { const r = new FileReader(); r.onload = () => done(r.result); r.readAsDataURL(blob); }) };
    pressed('[data-face]', () => false);
    drawPhoto();
  });
  $('form', root).addEventListener('submit', async (e) => {
    e.preventDefault();
    const joined = await send(e.submitter, () => api.post('/mit/api/beitreten', { code: typed(), name: $('#name', root).value, avatar: face, alcohol }));
    if (!joined) return;
    setCode(typed().trim().toUpperCase());
    forgetDrafts();
    // Klappt nur das Foto nicht, spielt man mit dem Avatar.
    if (photo) await api.post(here('/mit/api/bild'), photo.blob).catch((err) => toast(t(err.message), { kind: 'error' }));
    play(typed().trim().toUpperCase());
  });
}

const waiting = (title, text) => html`<div class="stack center"><h1 class="section-title">${title}</h1><p class="body-copy">${text}</p></div>`;

/** Gruppen-Urteil: Hat die Person es geschafft? */
function judging(s) {
  const { mine, verdict } = s.vote;
  const button = (ok, label) => html`<button type="button" class="option option--${ok ? 3 : 0}" data-vote="${ok ? 'ja' : 'nein'}" aria-pressed="${mine === ok}"><span>${label}</span></button>`;
  return {
    more: 'urteil',
    page: () => html`<div class="stack"><p class="meta-label">${s.victim.name} macht</p><p class="dare-text">${s.victim.choice.text}</p><h1 class="section-title">Geschafft?</h1><div class="answers votes" data-part="votes"></div>${s.proof ? proofButton() : ''}</div>`,
    parts: { votes: verdict === null ? html`${button(true, t('Geschafft'))}${button(false, t('Nicht geschafft'))}` : html`<p class="panel-title">${verdict ? t('Die Gruppe sagt: geschafft!') : t('Die Gruppe sagt: nicht geschafft!')}</p>` },
  };
}

function myPenalty(s) {
  const { choice, failed, passed_by: from } = s.victim;
  const drink = choice?.kind === 'trinken';
  const instead = s.me.alcohol ? t`${sipsText(s.sips)} trinken` : t('Kleine Aufgabe');
  if (choice) {
    // Solange die anderen urteilen, kann man nur noch kneifen.
    const open = s.vote?.verdict === null;
    return {
      more: choice.kind,
      page: () => html`<div class="stack">
        <h1 class="section-title">${failed ? t('Nicht geschafft') : drink && !s.me.alcohol ? t('Kleine Aufgabe') : { wahrheit: t('Wahrheit'), pflicht: t('Pflicht'), trinken: t('Trinken') }[choice.kind]}</h1>
        <p class="dare-text">${drink && s.me.alcohol ? t`${sipsText(s.sips)}. Prost!` : choice.text}</p><div class="stack" data-part="done"></div></div>`,
      parts: {
        done: html`${open ? html`<p class="body-copy">Die anderen urteilen, ob du es geschafft hast.</p>` : html`${s.vote ? html`<p class="panel-title">${s.vote.verdict ? t('Geschafft!') : t('Die Gruppe sagt: nicht geschafft!')}</p>` : ''}<button type="button" class="btn btn--primary is-big" data-done>${s.vote ? t('Weiter') : t('Erledigt')}</button>`}
          ${drink || s.vote?.verdict !== null && s.vote ? '' : html`<button type="button" class="btn is-big" data-choose="trinken">Lieber: ${instead}</button>`}`,
      },
    };
  }
  return {
    page: () => html`<div class="stack">
      <h1 class="section-title">Du bist dran</h1>
      <p class="body-copy">${from ? t`${from} hat dir die Strafe mit dem Joker geschickt. ` : ''}Für Wahrheit oder Pflicht gibt es 200 Punkte.</p>
      <button type="button" class="option option--1" data-choose="wahrheit"><span>Wahrheit</span></button>
      <button type="button" class="option option--0" data-choose="pflicht"><span>Pflicht</span></button>
      <button type="button" class="option option--2" data-choose="trinken"><span>${instead}</span></button>
      ${s.joker ? html`<button type="button" class="btn is-big" data-joker>Joker: Strafe weitergeben</button><div class="seats" data-targets hidden>${s.joker.map((p) => html`<button type="button" class="btn" data-pass="${p.id}">${chip(p)}</button>`)}</div>` : ''}
    </div>`,
    after: (fresh) => { if (fresh) haptic('press'); },
  };
}

const amount = (n, unit) => `${n.toLocaleString(locale())} ${unit ?? ''}`.trim();

const guess = ({ me, question: { unit } }) => html`${me.answer === null ? '' : html`<p class="panel-title">Dein Tipp: ${amount(me.answer, unit)}</p>`}<form class="stack stack--tight" data-guess>
    <div class="field"><label for="guess">Deine Zahl${unit ? ` (${unit})` : ''}</label><input class="input guess" id="guess" type="number" step="1" required autocomplete="off" disabled></div>
    <button class="btn ${me.answer === null ? 'btn--primary' : ''} is-big" disabled>${me.answer === null ? t('Abschicken') : t('Ändern')}</button></form>`;

/** Trinken oder kleine Aufgabe, was gerade ansteht. */
const glass = (me) => (me.task_now ? html`<p class="dare-text">${me.task_now}</p>` : me.sips_now ? html`<p class="dare-text">Trink ${sipsText(me.sips_now)}. Prost!</p>` : '');

const views = {
  ...groupViews(root),
  ...headlineViews(glass),
  lobby: (s) => ({
    page: () => html`<div class="stack center"><span class="big-face">${picture(s.me)}</span><h1 class="section-title">Du bist dabei, ${s.me.name}</h1><p class="body-copy">Gleich denkst du dir Fragen und Strafen aus. Es geht los, sobald alle da sind.</p><button type="button" class="btn" data-picture>Bild ändern</button></div>`,
    more: s.me.image ?? s.me.avatar,
  }),
  erklaerung: () => ({ page: () => waiting(t('Kurz zuhören'), t('Auf dem großen Bildschirm steht, wie es geht.')) }),
  kategorie: (s) => ({ page: () => waiting(s.category, t('Neue Kategorie. Schau auf den großen Bildschirm.')) }),
  frage: (s) => ({
    page: () => (s.question.mine
      ? waiting(t('Deine Frage'), t('Die anderen tippen gerade und sehen, dass sie von dir kommt.'))
      : html`<div class="stack">
          <div class="timer" data-timer><span class="big-number" data-seconds></span><div class="timer-bar"><span></span></div></div>
          ${s.question.multi ? html`<p class="several">Mehrere Antworten sind richtig</p>` : ''}${s.double ? html`<p class="meta-label">Letzte Frage, zählt doppelt</p>` : ''}${s.question.image ? html`<img class="photo" src="/mit/bild/${s.question.image}?gross=1" alt="Foto zur Frage">` : ''}${fromAuthor(s.question)}<h1 class="serif-heading">${s.question.title}</h1>
          <div class="answers" data-part="answers"></div><div data-part="change"></div>
        </div>`),
    parts: s.question.mine ? {} : { answers: s.question.poll ? ballot(s) : s.question.estimate ? guess(s) : choices(s), change: s.me.answer === null ? html`` : html`<p class="hint">Bis die Zeit um ist, kannst du noch ändern. Das Tempo zählt ab der letzten Änderung.</p>` },
    after: (fresh) => {
      if (s.question.mine) return;
      const unlock = () => { for (const b of root.querySelectorAll('[data-answer], [data-pick], [data-picks], [data-guess] :is(input, button)')) b.disabled = false; };
      if (fresh) countdown($('[data-timer]', root), s, unlock);
      else if (serverNow() >= s.opens_at) unlock();
    },
  }),
  ergebnis: (s) => ({
    page: () => {
      if (s.question.poll) return pollResult(s);
      const { number, mine: own } = s.question;
      if (number && !own) {
        return html`<div class="stack"><div class="verdict verdict--${s.me.right ? 'right' : 'calm'} stack stack--tight center"><h1 class="section-title">${s.me.right ? t('Am nächsten dran') : s.me.answer === null ? t('Nicht geschätzt') : t`${amount(Math.abs(s.me.answer - number.value), number.unit)} daneben`}</h1>${s.me.gained ? html`<p class="panel-title">+${s.me.gained} Punkte</p>` : ''}${betResult(s.me)}</div>
          <p class="body-copy">Richtig war: <strong>${amount(number.value, number.unit)}</strong></p>${fromAuthor(s.question)}</div>`;
      }
      const kind = s.question.mine ? 'calm' : s.me.right ? 'right' : 'wrong';
      const title = { calm: t('Deine Frage'), right: t('Richtig'), wrong: t('Falsch') }[kind];
      return html`<div class="stack">
        <div class="verdict verdict--${kind} stack stack--tight center"><h1 class="section-title">${title}</h1>${s.me.gained ? html`<p class="panel-title">+${s.me.gained} Punkte</p>` : ''}${betResult(s.me)}${s.question.mine && !s.me.gained ? html`<p>Zu leicht oder zu schwer, dafür gibt es keine Punkte.</p>` : ''}</div>
        <p class="body-copy">Richtig war: <strong>${s.question.number ? amount(s.question.number.value, s.question.number.unit) : s.question.solution}</strong></p>
        ${kind === 'wrong' ? html`<p class="body-copy">${s.me.said ? html`Deine Antwort: <strong>${s.me.said}</strong>` : t('Von dir kam keine Antwort an.')}</p>` : ''}${s.question.mine ? '' : fromAuthor(s.question)}
      </div>`;
    },
  }),
  auslosung: (s) => ({
    page: () => (s.me.waiting === null ? waiting(t('Glück gehabt'), t('Diese Strafen treffen andere.'))
      : waiting(t('Du bist dabei'), s.me.waiting ? t`Vor dir ${s.me.waiting === 1 ? t('ist noch jemand') : t`sind noch ${s.me.waiting}`} dran.` : t('Du bist als Erstes dran.'))),
  }),
  duell: (s) => ({ page: () => (s.duel ? waiting(t('Du bist im Duell'), t('Gleich tippst du, so schnell du kannst.')) : waiting(t('Duell'), t('Schau auf den großen Bildschirm.'))) }),
  tippen: (s) => (s.duel ? duelView(s, root) : { page: () => waiting(t('Duell'), t('Feuer die beiden an!')) }),
  duellende: (s) => ({
    page: () => (s.duel ? html`<div class="stack center"><h1 class="section-title">${s.duel.won ? t('Gewonnen') : t('Verloren')}</h1>${s.duel.won ? html`<p class="panel-title">+300 Punkte</p>` : glass(s.me)}</div>` : s.me.joined ? html`<div class="stack center"><h1 class="section-title">Mitgefangen</h1><p class="body-copy">${s.mate} hat verloren.</p>${glass(s.me)}</div>` : waiting(t('Duell'), t('Schau auf den großen Bildschirm.'))),
  }),
  ereignis: (s) => ({
    page: () => ({
      runde: () => waiting(t('Alle trinken'), t('Einen Schluck, egal ob mit oder ohne Alkohol. Prost!')),
      regel: () => waiting(t('Neue Regel'), t`${s.house_rule.text} Gilt zehn Minuten.`),
      doppelt: () => waiting(t('Doppelte Strafe'), t('Bei der nächsten Frage zählen alle Strafen doppelt.')),
    }[s.event]()),
  }),
  prost: (s) => ({
    page: () => {
      if (s.me.task_now) return html`<div class="stack center"><h1 class="section-title">Kleine Aufgabe</h1>${s.me.joined ? html`<p class="body-copy">Weil ${s.mate} dran ist</p>` : ''}<p class="dare-text">${s.me.task_now}</p></div>`;
      return s.me.sips_now ? waiting(t`Trink ${sipsText(s.me.sips_now)}`, s.me.joined ? t`Zusammen mit ${s.mate}. Prost!` : t('Prost!')) : waiting(t('Du bist fein raus'), either('Die anderen trinken gerade.', 'Die anderen sind gerade dran.'));
    },
  }),
  strafe: (s) => {
    const { victim } = s;
    return victim.me ? myPenalty(s) : { more: s.proof ? 'foto' : '', page: () => html`${waiting(t`${victim.name} ist dran`, s.me.waiting ? t('Du kommst auch noch.') : t('Schau auf den großen Bildschirm.'))}${s.proof ? html`<div class="proof-row">${proofButton()}</div>` : ''}`, ...(s.vote && judging(s)) };
  },
  preise: () => ({ page: () => waiting(t('Es gibt Preise'), t('Schau auf den großen Bildschirm.')) }),
  ende: (s) => ({
    page: () => html`<div class="stack center"><span class="big-face">${picture(s.me)}</span><h1 class="section-title">Das war es, ${s.me.name}</h1><p class="body-copy">Dein Platz kommt auf dem großen Bildschirm. Danke fürs Mitspielen!</p>${s.recap ? html`<a class="btn is-big" href="/mit/rueckblick.html#${s.recap}">Rückblick ansehen</a>` : ''}</div>`,
  }),
};

const pauseView = ({ paused, wish }) => (paused.until ? {
  page: () => html`<div class="stack center"><h1 class="section-title">${paused.trial ? t('Probe') : t('Gleich ist es so weit')}</h1><p class="phone-clock" data-clock role="timer"></p></div>`,
  after: (fresh) => { if (fresh) untilMidnight($('[data-clock]', root), paused.until, wish, () => haptic('success')); },
} : { page: () => waiting(t('Pause'), t('Gleich geht es weiter.')) });

root.addEventListener('submit', (e) => {
  if (!e.target.matches('[data-guess]')) return;
  e.preventDefault();
  const { step } = state;
  send(e.submitter, () => api.post(here('/mit/api/antwort'), { step, value: Number($('#guess', root).value) }));
});

let ruleTimer = null;
/** Die Regel für zehn Minuten steht so lange oben auf jedem Handy. */
function houseRule(rule) {
  clearTimeout(ruleTimer);
  const el = $('[data-rule]');
  const left = rule ? rule.until - serverNow() : 0;
  el.hidden = left <= 0;
  if (left <= 0) return;
  render(el, html`<strong>Regel:</strong> ${rule.text}`);
  ruleTimer = setTimeout(() => { el.hidden = true; }, left);
}

let dealTimer = null;
let lastDeal = null;
/** Vom Admin-Handy zum Trinken verdonnert: steht eine Weile oben, egal was sonst läuft. */
function dealt(deal) {
  clearTimeout(dealTimer);
  const el = $('[data-deal]');
  const left = deal ? deal.until - serverNow() : 0;
  el.hidden = left <= 0;
  if (left <= 0) return;
  render(el, html`<strong>${t`${deal.by} bestimmt:`}</strong> ${deal.task || t`Trink ${sipsText(deal.sips)}. Prost!`}`);
  if (deal.n !== lastDeal) haptic('press');
  lastDeal = deal.n;
  dealTimer = setTimeout(() => { el.hidden = true; }, left);
}

let state = null;
root.addEventListener('click', (e) => {
  const btn = e.target.closest('button');
  if (!btn || !state) return;
  const { step } = state;
  if (btn.dataset.answer) send(btn, () => api.post(here('/mit/api/antwort'), { step, value: Number(btn.dataset.answer) }));
  if (btn.dataset.pick) togglePick(btn, step, (value) => api.post(here('/mit/api/antwort'), { step, value, open: true }));
  if (btn.matches('[data-picks]')) send(btn, async () => api.post(here('/mit/api/antwort'), { step, value: await picked() }));
  if (btn.dataset.choose) send(btn, () => api.post(here('/mit/api/strafe'), { step, kind: btn.dataset.choose }));
  if (btn.dataset.vote) send(btn, () => api.post(here('/mit/api/urteil'), { step, ok: btn.dataset.vote === 'ja' }));
  if (btn.dataset.pass) send(btn, () => api.post(here('/mit/api/joker'), { step, to: Number(btn.dataset.pass) }));
  if (btn.matches('[data-shoot]')) btn.nextElementSibling.click();
  if (btn.dataset.stake) send(btn, () => api.post(here('/mit/api/wette'), { step, stake: Number(btn.dataset.stake) }));
  if (btn.matches('[data-joker]')) { btn.hidden = true; $('[data-targets]', root).hidden = false; }
  if (btn.matches('[data-done]')) send(btn, () => api.post(here('/mit/api/erledigt'), { step }));
});

document.addEventListener('click', (e) => { if (state && e.target.closest('[data-picture]')) openPicture(state.me, send); });
root.addEventListener('change', (e) => { if (e.target.matches('[data-proof]')) sendProof(e.target, state.step); });

const bar = $('[data-react]');
const drawBar = reactionBar(bar);
const showAdmin = adminBar($('[data-admin]'), send);
/** Die Emojis verschwinden, solange man etwas zu tun hat, damit niemand danebentippt. */
const isBusy = (s) => (s.phase === 'frage' && !s.question.mine && s.me.answer === null) || (s.phase === 'tippen' && s.duel) || (s.phase === 'wette' && !s.bet.mine && s.bet.stake === null) || (s.phase === 'strafe' && s.victim.me) || (s.phase === 'schlagzeile' && !s.headline.mine && s.headline.vote === null);

/** Was den ganzen Abend oben steht: die laufende Regel und der Trinkpartner. */
function headlines(s) {
  houseRule(s.phase === 'ende' ? null : s.house_rule);
  dealt(s.deal);
  const mate = $('[data-mate]');
  mate.hidden = !s.mate || ['partner', 'ende'].includes(s.phase);
  if (!mate.hidden) render(mate, html`<strong>${partnerName()}:</strong> ${s.mate}`);
  // Beim Schreiben kommt der große Knopf erst, wenn die eigenen Fragen fertig sind: So drückt niemand beim Tippen daneben.
  showAdmin(s, !s.paused && (isBusy(s) || Boolean(s.tasks && !s.ready)));
  bar.hidden = !s.reactions || Boolean(s.tasks) || (!s.paused && isBusy(s));
}

function show(s) {
  const moved = state?.step !== s.step;
  state = s;
  setLang(s.lang);
  drawBar();
  setDry(s.dry);
  showName(s.name, t('Mitspielen'));
  showLook(s);
  paintMe(html`${s.me.team === null ? '' : html`<span class="team-tag option--${s.me.team}">${teamName(s.me.team)}</span> `}<strong>${s.me.score} Punkte</strong><button type="button" class="my-picture" data-picture aria-label="Dein Bild ändern" title="Dein Bild ändern">${picture(s.me)}</button>`);
  headlines(s);
  if (s.tasks && !s.paused) { writingView({ root, state: s, moved, send }); paint = painter(root); return; }
  const { page, parts, after, more = '' } = s.paused ? pauseView(s) : views[s.phase](s);
  const fresh = paint([s.step, more, s.paused?.at, s.paused?.until, timing(s)].join('|'), page, parts);
  after?.(fresh);
  if (moved) scrollTo(0, 0);
}

function lost(on) {
  $('.banner')?.remove();
  if (!on) return;
  const el = Object.assign(document.createElement('div'), { className: 'banner' });
  el.setAttribute('role', 'status');
  render(el, html`<div class="wrap">Verbindung weg. Ich versuche es weiter.</div>`);
  $('.site-header').after(el);
}

function play(code) {
  setCode(code);
  visit++;
  stop?.abort();
  stop = new AbortController();
  paint = painter(root);
  state = null;
  stayAwake(stop.signal);
  live(here('/mit/api/live'), { signal: stop.signal, onState: show, onLost: lost, onGone: () => { state = null; joinView().then(comeBack); } });
}

/** Holt die Spielleitung das Quiz aus dem Archiv zurück, geht es hier von selbst weiter. Nicht mehr, sobald jemand etwas eintippt. */
function comeBack() {
  const form = $('form', root);
  if (state || !form) return;
  const until = Date.now() + 30 * 60 * 1000;
  const timer = setInterval(async () => {
    const idle = () => form.isConnected && !$('#name', form).value && !$('[data-seat]', form);
    if (!idle() || Date.now() > until) { clearInterval(timer); return; }
    if (document.hidden) return;
    const { code } = await api.get(here('/mit/api/ich')).catch(() => ({}));
    if (code && idle()) { clearInterval(timer); start(); }
  }, 5000);
}

async function start() {
  try {
    // Ein anderer QR-Code ist ein anderes Quiz. Der Platz im alten bleibt.
    setCode(linkCode());
    const { code } = await api.get(here('/mit/api/ich'));
    if (code) play(code); else joinView();
  } catch (err) {
    render(root, html`<div class="alert-box" role="alert"><h1 class="panel-title">Keine Verbindung</h1><span>${t(err.message)}</span><button type="button" class="btn" data-again>Noch einmal versuchen</button></div>`);
    $('[data-again]', root).addEventListener('click', start);
  }
}
helpButton(() => about(linkCode()));
addEventListener('hashchange', start);
start();
