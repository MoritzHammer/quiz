// Überlegungsphase am Handy: je Kategorie eine Frage, dazu eine Wahrheit und eine Pflicht.
import { api } from '/kit/js/api.js';
import { $, html, render } from '/kit/js/dom.js';
import { shrink } from './foto.js';
import { currentCode, here } from './platz.js';

const sips = (n) => (n === 1 ? 'einen Schluck' : `${n} Schlucke`);
/** Wen eine Frage mit vier Antworten trifft, passend zu den Einstellungen. Der Autor setzt immer aus. */
function whoDrinks({ losers, sips: big, rest_sips: small }) {
  const dare = `Wahrheit oder Pflicht. Wer kneift, trinkt ${sips(big)}`;
  if (losers >= 20) return `Alle, die falsch raten, bekommen ${dare}. Du setzt aus.`;
  if (!losers) return small ? `Alle, die falsch raten, trinken ${sips(small)}. Du setzt aus.` : 'Diesmal trinkt niemand. Du setzt aus.';
  const drawn = losers === 1 ? 'wird eine Person ausgelost und bekommt' : `werden bis zu ${losers} ausgelost und bekommen`;
  return `Von allen, die falsch raten, ${drawn} ${dare}.${small ? ` Die übrigen trinken ${sips(small)}.` : ''} Du setzt aus.`;
}

const KEY = 'quiz_entwurf';
const PENALTIES = 'strafen';
let open = null; // Nummer der Kategorie, 'strafen' oder null für die Übersicht

// Entwürfe überleben Neuladen und ein gesperrtes Handy.
// Je Quiz eigene, die ohne Code stammen von vor Version 0.2.
const place = () => `${KEY}_${currentCode()}`;
const drafts = () => { try { return JSON.parse(localStorage.getItem(place()) ?? localStorage.getItem(KEY)) || {}; } catch { return {}; } };
const keep = (all) => { try { localStorage.setItem(place(), JSON.stringify(all)); } catch { /* dann eben ohne */ } };

/** Neues Spiel, neue Zettel. */
export const forgetDrafts = () => keep({});

/** Entwürfe hängen an der Kategorie, nicht an der Nummer: Die kann sich mit den Einstellungen verschieben. */
const slot = (s, item) => (item === PENALTIES ? item : `f:${s.tasks[item].category}`);
const isDone = (s, item) => (item === PENALTIES ? Boolean(s.penalties.truth) : Boolean(s.tasks[item].question));
const items = (s) => [...s.tasks.keys(), PENALTIES];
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
      <h1 class="section-title">${s.ready ? 'Alles fertig' : 'Denk dir was aus'}</h1>
      <p class="body-copy">${s.ready ? (s.early ? 'Danke! Am Abend öffnest du einfach denselben Link oder scannst den QR-Code. Bis dahin kannst du noch etwas ändern.' : 'Sobald alle so weit sind, geht es los. Bis dahin kannst du noch etwas ändern.') : 'Es fehlt noch etwas.'}</p>
      <ul class="list">${list.map((i) => html`<li><button type="button" class="list-row" data-open="${i}">
        <span class="grow list-row-title">${i === PENALTIES ? 'Wahrheit und Pflicht' : s.tasks[i].category}</span>
        <span class="badge ${isDone(s, i) ? 'badge--done' : ''}">${isDone(s, i) ? 'Fertig' : 'Offen'}</span></button></li>`)}</ul>
      <button type="button" class="btn is-big" data-picture>Dein Bild ändern</button>
    </div>`);
    $('.list', root).addEventListener('click', (e) => {
      const value = e.target.closest('[data-open]')?.dataset.open;
      if (!value) return;
      open = value === PENALTIES ? value : Number(value);
      draw(root, s, send);
    });
    return;
  }

  const step = `Schritt ${list.indexOf(open) + 1} von ${list.length}`;
  const saved = drafts()[slot(s, open)];
  if (open === PENALTIES) {
    const p = saved ?? s.penalties;
    render(root, html`<div data-writing><form class="stack">
      <p class="meta-label">${step}</p>
      <h1 class="section-title">Wahrheit und Pflicht</h1>
      <p class="body-copy">Das trifft jemand anderen, der eine Frage falsch hat. Wer kneift, trinkt.</p>
      <div class="field"><label for="truth">Wahrheit: eine Frage, die man ehrlich beantworten muss</label><textarea class="textarea" id="truth" required maxlength="160" placeholder="Was war dieses Jahr dein peinlichster Moment?">${p.truth}</textarea></div>
      <div class="field"><label for="dare">Pflicht: etwas, das man machen muss</label><textarea class="textarea" id="dare" required maxlength="160" placeholder="Tanze 20 Sekunden ohne Musik.">${p.dare}</textarea></div>
      <button class="btn btn--primary is-big">Speichern</button>
      <button type="button" class="btn is-big" data-back>Übersicht</button>
    </form></div>`);
  } else {
    const task = s.tasks[open];
    const q = saved ?? task.question ?? { title: '', options: ['', '', '', ''], correct: 0, image: null };
    const kinds = [['wahl', 'Antworten'], ...(s.estimates ? [['zahl', 'Zahl']] : []), ...(s.polls ? [['stimmen', 'Abstimmung']] : [])];
    render(root, html`<div data-writing><form class="stack">
      <p class="meta-label">${step}</p>
      <h1 class="section-title">${task.category}</h1>
      ${task.hint ? html`<p class="body-copy">${task.hint}</p>` : ''}
      ${task.fixed ? html`<div class="stack stack--tight" data-fixed><p class="serif-heading">${task.fixed}</p><button type="button" class="btn" data-own>Eigene Frage schreiben</button></div>` : ''}
      <div class="field" data-title><label for="title">Deine Frage</label><textarea class="textarea" id="title" required maxlength="160">${q.title === task.fixed ? '' : q.title}</textarea>
        ${task.fixed ? html`<button type="button" class="btn" data-ready>Doch die fertige Frage</button>` : ''}</div>
      <input type="file" accept="image/*" id="question-photo" hidden>
      <div class="stack stack--tight" data-photo></div>
      ${kinds.length > 1 ? html`<div class="seg-group is-wide" data-kinds role="group" aria-label="Art der Frage">${kinds.map(([key, label]) => html`<button type="button" data-kind="${key}">${label}</button>`)}</div>` : ''}
      <p class="body-copy" data-when="wahl">${whoDrinks(s.rules)}</p>
      <p class="body-copy" data-when="zahl">Alle schätzen. Wer am weitesten daneben liegt, trinkt ${sips(s.rules.sips)}. Wer am nächsten dran ist, bekommt die meisten Punkte. Du setzt aus.</p>
      <fieldset class="field" data-when="wahl"><legend>Vier Antworten, markiere die richtige</legend>
        <div class="stack stack--tight">${(q.options.length ? q.options : ['', '', '', '']).map((o, i) => html`<div class="write-option">
          <label class="radio-box"><input type="radio" name="correct" value="${i}" ${q.correct === i ? html`checked` : ''} aria-label="Antwort ${i + 1} ist richtig"></label>
          <textarea class="input" rows="1" data-option aria-label="Antwort ${i + 1}" placeholder="Antwort ${i + 1}" required maxlength="60" autocomplete="off">${o}</textarea></div>`)}</div>
      </fieldset>
      <fieldset class="field" data-when="zahl"><legend>Die richtige Zahl</legend>
        <div class="number-row"><input class="input" id="number" type="number" step="1" required autocomplete="off" aria-label="Zahl" placeholder="42" value="${q.number?.value}"><input class="input" id="unit" maxlength="20" autocomplete="off" aria-label="Einheit, zum Beispiel Kilometer" placeholder="Einheit, z. B. Kilometer" value="${q.number?.unit}"></div>
      </fieldset>
      <p class="body-copy" data-when="stimmen">Alle wählen jemanden aus der Runde. Wer die meisten Stimmen bekommt, trinkt ${sips(s.rules.sips)} und kassiert Punkte. Du stimmst mit ab.</p>
      <button class="btn btn--primary is-big">Speichern</button>
      <button type="button" class="btn is-big" data-back>Übersicht</button>
    </form></div>`);
  }
  scrollTo(0, 0);

  const form = $('form', root);
  const mine = open;
  const key = slot(s, open);
  let image = open === PENALTIES ? null : (saved ?? s.tasks[open].question)?.image ?? null;
  const before = saved ?? s.tasks[open]?.question;
  // Mit einer festen Frage braucht es nur Antworten, außer man will selbst eine schreiben.
  const fixed = s.tasks[open]?.fixed;
  let own = !fixed || Boolean(before?.poll || before?.number || (before?.title && before.title !== fixed));
  let kind = before?.poll ? 'stimmen' : before?.number ? 'zahl' : 'wahl';
  const read = () => (mine === PENALTIES
    ? { truth: $('#truth', form).value, dare: $('#dare', form).value }
    : { title: own ? $('#title', form).value : fixed, options: [...form.querySelectorAll('[data-option]')].map((i) => i.value), correct: Number($('[name="correct"]:checked', form).value), image, number: kind === 'zahl' ? { value: Math.round(Number($('#number', form).value)), unit: $('#unit', form).value } : null, poll: kind === 'stimmen' });
  const remember = () => keep({ ...drafts(), [key]: read() });
  form.addEventListener('input', remember);
  // Lange Antworten brechen um, das Feld wächst mit. Eine neue Zeile gibt es nicht.
  const answers = [...form.querySelectorAll('[data-option]')];
  const grow = () => {
    for (const el of answers) el.style.setProperty('--lines', 'auto');
    for (const el of answers) if (el.scrollHeight) el.style.setProperty('--lines', `${el.scrollHeight + el.offsetHeight - el.clientHeight}px`);
  };
  for (const [i, el] of answers.entries()) el.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); answers[i + 1]?.focus(); } });
  form.addEventListener('input', (e) => { if (e.target.matches('[data-option]')) grow(); });
  // Ausgeblendete Felder sind gesperrt, sonst hielten sie das Speichern auf.
  const syncKind = () => {
    for (const el of form.querySelectorAll('[data-when]')) { el.hidden = el.dataset.when !== kind; el.disabled = el.hidden; }
    if (mine !== PENALTIES) {
      const title = $('#title', form);
      title.placeholder = kind === 'stimmen' ? 'Wer von uns würde am ehesten …?' : '';
      title.disabled = !own;
      $('[data-title]', form).hidden = !own;
      for (const el of form.querySelectorAll('[data-fixed]')) el.hidden = own;
      // Eine feste Frage hat immer vier Antworten.
      for (const el of form.querySelectorAll('[data-kinds]')) el.hidden = !own;
      grow();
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
  if (mine !== PENALTIES) photoField(form, () => image, (id) => { image = id; remember(); }, send);
  $('[data-back]', form).addEventListener('click', () => { open = null; draw(root, s, send); });
  form.addEventListener('submit', async (e) => {
    e.preventDefault();
    const body = read();
    const ok = await send(e.submitter, () => (mine === PENALTIES ? api.post(here('/mit/api/strafen'), body) : api.post(here('/mit/api/frage'), { slot: mine, ...body })));
    if (!ok || !form.isConnected) return;
    const all = drafts();
    delete all[key];
    keep(all);
    // Der neue Stand vom Server kommt vielleicht erst gleich, hier gilt er schon.
    if (mine === PENALTIES) s.penalties = body; else s.tasks[mine].question = body;
    s.ready = nextOpen(s) === null;
    open = nextOpen(s);
    draw(root, s, send);
  });
}

/** Foto zur Frage: aufnehmen oder aussuchen, ansehen, wieder entfernen. */
function photoField(form, get, set, send) {
  const [host, input] = [$('[data-photo]', form), $('#question-photo', form)];
  const show = () => render(host, get()
    ? html`<img class="photo" src="/mit/bild/${get()}?gross=1" alt="Dein Foto zur Frage"><button type="button" class="btn" data-drop>Foto entfernen</button>`
    : html`<button type="button" class="btn" data-add>Foto dazu</button>`);
  show();
  host.addEventListener('click', (e) => {
    if (e.target.closest('[data-add]')) input.click();
    if (e.target.closest('[data-drop]')) { set(null); show(); }
  });
  input.addEventListener('change', async () => {
    const [file] = input.files;
    if (!file) return;
    const btn = $('[data-add]', host);
    btn.textContent = 'Foto wird gesendet';
    await send(btn, async () => { set((await api.post(here('/mit/api/foto'), await shrink(file, { size: 1200 }))).image); });
    input.value = '';
    if (host.isConnected) show();
  });
}
