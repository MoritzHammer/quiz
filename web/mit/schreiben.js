// Überlegungsphase am Handy: je Kategorie eine Frage, dazu eine Wahrheit, eine Pflicht und ein Foto zu einer Schlagzeile.
import { api } from '/kit/js/api.js';
import { $, render } from '/kit/js/dom.js';
import { answerFields, bindAnswers } from './antworten.js';
import { writers } from './fertig.js';
import { photoField } from './foto.js';
import { currentCode, here } from './platz.js';
import { headlineForm } from './schlagzeile.js';
import { either, pay, pays } from './worte.js';
import { html, t } from './sprache.js';

/** Wen eine Frage mit vier Antworten trifft, passend zu den Einstellungen. Der Autor setzt immer aus. */
function whoDrinks({ losers, sips: big, rest_sips: small }) {
  const dare = t`Wahrheit oder Pflicht. Wer kneift, ${pays(big)}`;
  if (losers >= 20) return t`Alle, die falsch raten, bekommen ${dare}. Du setzt aus.`;
  if (!losers) return small ? t`Alle, die falsch raten, ${pay(small)}. Du setzt aus.` : t`Diesmal ${either('trinkt niemand', 'muss niemand ran')}. Du setzt aus.`;
  const drawn = losers === 1 ? t('wird eine Person ausgelost und bekommt') : t`werden bis zu ${losers} ausgelost und bekommen`;
  return t`Von allen, die falsch raten, ${drawn} ${dare}.${small ? t` Die übrigen ${pay(small)}.` : ''} Du setzt aus.`;
}

const KEY = 'quiz_entwurf';
const PENALTIES = 'strafen';
const HEADLINE = 'schlagzeile';
let open = null; // Nummer der Kategorie, 'strafen', 'schlagzeile' oder null für die Übersicht

// Entwürfe überleben Neuladen und ein gesperrtes Handy.
// Je Quiz eigene, die ohne Code stammen von vor Version 0.2.
const place = () => `${KEY}_${currentCode()}`;
const drafts = () => { try { return JSON.parse(localStorage.getItem(place()) ?? localStorage.getItem(KEY)) || {}; } catch { return {}; } };
const keep = (all) => { try { localStorage.setItem(place(), JSON.stringify(all)); } catch { /* dann eben ohne */ } };

/** Neues Spiel, neue Zettel. */
export const forgetDrafts = () => keep({});

/** Entwürfe hängen an der Kategorie, nicht an der Nummer: Die kann sich mit den Einstellungen verschieben. */
const slot = (s, item) => (typeof item === 'string' ? item : `f:${s.tasks[item].category}`);
const isDone = (s, item) => Boolean(item === PENALTIES ? s.penalties.truth : item === HEADLINE ? s.headline.image : s.tasks[item].question);
const label = (s, item) => ({ [PENALTIES]: t('Wahrheit und Pflicht'), [HEADLINE]: t('Foto zur Schlagzeile') }[item] ?? s.tasks[item].category);
const items = (s) => [...s.tasks.keys(), PENALTIES, ...(s.headline ? [HEADLINE] : [])];
const nextOpen = (s) => items(s).find((i) => !isDone(s, i)) ?? null;

export function writingView({ root, state, moved, send }) {
  if (moved) open = nextOpen(state);
  // Wer gerade tippt, wird nicht gestört.
  else if (root.querySelector('[data-writing] form')) return;
  draw(root, state, send);
}

function draw(root, s, send) {
  const list = items(s);
  if (open === null) {
    render(root, html`<div class="stack" data-writing>
      <h1 class="section-title">${s.ready ? t('Alles fertig') : t('Denk dir was aus')}</h1>
      <p class="body-copy">${s.ready ? (s.early ? t('Danke! Am Abend öffnest du einfach denselben Link oder scannst den QR-Code. Bis dahin kannst du noch etwas ändern.') : t('Sobald alle so weit sind, geht es los. Bis dahin kannst du noch etwas ändern.')) : t('Es fehlt noch etwas.')}</p>
      <ul class="list">${list.map((i) => html`<li><button type="button" class="list-row" data-open="${i}">
        <span class="grow list-row-title">${label(s, i)}</span>
        <span class="badge ${isDone(s, i) ? 'badge--done' : ''}">${isDone(s, i) ? t('Fertig') : t('Offen')}</span></button></li>`)}</ul>
      <button type="button" class="btn is-big" data-picture>Dein Bild ändern</button>
      <section class="stack"><h2 class="panel-title">Wer ist fertig?</h2>${writers(s.writers.map((w) => (w.me ? { ...w, ready: s.ready } : w)))}</section>
    </div>`);
    $('.list', root).addEventListener('click', (e) => {
      const value = e.target.closest('[data-open]')?.dataset.open;
      if (!value) return;
      open = [PENALTIES, HEADLINE].includes(value) ? value : Number(value);
      draw(root, s, send);
    });
    return;
  }

  const step = t`Schritt ${list.indexOf(open) + 1} von ${list.length}`;
  const saved = drafts()[slot(s, open)];
  let q = null;
  if (open === HEADLINE) {
    headlineForm({
      root, step, send, headline: s.headline, alcohol: s.me.alcohol,
      draft: { get: () => saved, set: (value) => keep({ ...drafts(), [HEADLINE]: value }) },
      onBack: () => { open = null; draw(root, s, send); },
      onSaved: (headline) => { s.headline = headline; saveDone(root, s, send, HEADLINE); },
    });
    scrollTo(0, 0);
    return;
  }
  if (open === PENALTIES) {
    const p = saved ?? s.penalties;
    render(root, html`<div data-writing><form class="stack">
      <p class="meta-label">${step}</p>
      <h1 class="section-title">Wahrheit und Pflicht</h1>
      <p class="body-copy">Das trifft jemand anderen, der eine Frage falsch hat. Wer kneift, ${either('trinkt', 'bekommt eine kleine Aufgabe')}.</p>
      <div class="field"><label for="truth">Wahrheit: eine Frage, die man ehrlich beantworten muss</label><textarea class="textarea" id="truth" required maxlength="160" placeholder="Was war dieses Jahr dein peinlichster Moment?">${p.truth}</textarea></div>
      <div class="field"><label for="dare">Pflicht: etwas, das man machen muss</label><textarea class="textarea" id="dare" required maxlength="160" placeholder="Tanze 20 Sekunden ohne Musik.">${p.dare}</textarea></div>
      <button class="btn btn--primary is-big">Speichern</button>
      <button type="button" class="btn is-big" data-back>Übersicht</button>
    </form></div>`);
  } else {
    const task = s.tasks[open];
    q = saved ?? task.question ?? { title: '', options: ['', '', '', ''], correct: 0, image: null, number: task.price && s.estimates ? { unit: t('Euro') } : null };
    const kinds = [['wahl', t('Antworten')], ...(s.estimates ? [['zahl', t('Zahl')]] : []), ...(s.polls ? [['stimmen', t('Abstimmung')]] : [])];
    render(root, html`<div data-writing><form class="stack">
      <p class="meta-label">${step}, Kategorie</p>
      <h1 class="section-title">${task.category}</h1>
      ${task.hint ? html`<p class="body-copy">${task.hint}</p>` : ''}
      <p class="body-copy"><strong>Das ist nur das grobe Thema.</strong> Frag, was du willst: über dich, über jemand anderen oder ganz allgemein. Es muss nur ungefähr passen.</p>
      ${task.fixed ? html`<div class="stack stack--tight" data-fixed><p class="serif-heading">${task.fixed}</p><button type="button" class="btn" data-own>Eigene Frage schreiben</button></div>` : ''}
      <div class="field" data-title><label for="title">Deine Frage</label><textarea class="textarea" id="title" required maxlength="160">${q.title === task.fixed ? '' : q.title}</textarea>
        ${task.fixed ? html`<button type="button" class="btn" data-ready>Doch die fertige Frage</button>` : ''}</div>
      <input type="file" accept="image/*" id="question-photo" hidden>
      <div class="stack stack--tight" data-photo></div>
      ${kinds.length > 1 ? html`<div class="seg-group is-wide" data-kinds role="group" aria-label="Art der Frage">${kinds.map(([key, label]) => html`<button type="button" data-kind="${key}">${label}</button>`)}</div>` : ''}
      <p class="body-copy" data-when="wahl">${whoDrinks(s.rules)}</p>
      <p class="body-copy" data-when="zahl">Alle schätzen. Wer am weitesten daneben liegt, ${pays(s.rules.sips)}. Wer am nächsten dran ist, bekommt die meisten Punkte. Du setzt aus.</p>
      ${answerFields(q)}
      <fieldset class="field" data-when="zahl"><legend>Die richtige Zahl</legend>
        <div class="number-row"><input class="input" id="number" type="number" step="1" required autocomplete="off" aria-label="Zahl" placeholder="42" value="${q.number?.value}"><input class="input" id="unit" maxlength="20" autocomplete="off" aria-label="Einheit, zum Beispiel Kilometer" placeholder="Einheit, z. B. Kilometer" value="${q.number?.unit}"></div>
      </fieldset>
      <p class="body-copy" data-when="stimmen">Alle wählen jemanden aus der Runde. Wer die meisten Stimmen hat, ${pays(s.rules.sips)} und kassiert Punkte. Du stimmst mit ab.</p>
      <button class="btn btn--primary is-big">Speichern</button>
      <button type="button" class="btn is-big" data-back>Übersicht</button>
    </form></div>`);
  }
  scrollTo(0, 0);

  const form = $('form', root);
  const mine = open;
  const key = slot(s, open);
  let image = q?.image ?? null;
  const answers = q && bindAnswers(form, q);
  const before = q;
  // Mit einer festen Frage braucht es nur Antworten, außer man will selbst eine schreiben.
  const fixed = s.tasks[open]?.fixed;
  let own = !fixed || Boolean(before?.poll || before?.number || (before?.title && before.title !== fixed));
  let kind = before?.poll ? 'stimmen' : before?.number ? 'zahl' : 'wahl';
  const read = () => (mine === PENALTIES
    ? { truth: $('#truth', form).value, dare: $('#dare', form).value }
    : { title: own ? $('#title', form).value : fixed, ...answers.read(), image, number: kind === 'zahl' ? { value: Math.round(Number($('#number', form).value)), unit: $('#unit', form).value } : null, poll: kind === 'stimmen' });
  const remember = () => keep({ ...drafts(), [key]: read() });
  form.addEventListener('input', remember);
  // Ausgeblendete Felder sind gesperrt, sonst hielten sie das Speichern auf.
  const syncKind = () => {
    for (const el of form.querySelectorAll('[data-when]')) { el.hidden = el.dataset.when !== kind; el.disabled = el.hidden; }
    if (mine !== PENALTIES) {
      const title = $('#title', form);
      title.placeholder = kind === 'stimmen' ? t('Wer von uns würde am ehesten …?') : '';
      title.disabled = !own;
      $('[data-title]', form).hidden = !own;
      for (const el of form.querySelectorAll('[data-fixed]')) el.hidden = own;
      // Zu einer festen Frage gehören immer Antworten zur Auswahl.
      for (const el of form.querySelectorAll('[data-kinds]')) el.hidden = !own;
      answers.grow();
    }
    for (const b of form.querySelectorAll('[data-kind]')) b.setAttribute('aria-pressed', String(b.dataset.kind === kind));
  };
  syncKind();
  form.addEventListener('click', (e) => {
    const next = e.target.closest('[data-kind]')?.dataset.kind;
    if (next) { kind = next; syncKind(); remember(); }
    if (e.target.closest('[data-own], [data-ready]')) {
      own = !own;
      kind = 'wahl';
      syncKind();
      remember();
      if (own) $('#title', form).focus();
    }
  });
  if (q) photoField({ form, input: $('#question-photo', form), add: t('Foto dazu'), alt: t('Dein Foto zur Frage'), get: () => image, set: (id) => { image = id; remember(); }, send });
  $('[data-back]', form).addEventListener('click', () => { open = null; draw(root, s, send); });
  form.addEventListener('submit', async (e) => {
    e.preventDefault();
    const body = read();
    const ok = await send(e.submitter, () => {
      if (mine === PENALTIES) return api.post(here('/mit/api/strafen'), body);
      if (kind === 'wahl') answers.check();
      return api.post(here('/mit/api/frage'), { slot: mine, ...body });
    });
    if (!ok || !form.isConnected) return;
    // Der neue Stand vom Server kommt vielleicht erst gleich, hier gilt er schon.
    if (mine === PENALTIES) s.penalties = body; else s.tasks[mine].question = body;
    saveDone(root, s, send, key);
  });
}

/** Gespeichert: Der Entwurf kann weg, weiter mit dem, was noch fehlt. */
function saveDone(root, s, send, key) {
  const all = drafts();
  delete all[key];
  keep(all);
  open = nextOpen(s);
  s.ready = open === null;
  draw(root, s, send);
}
