// Überlegungsphase am Handy: je Kategorie eine Frage, dazu eine Wahrheit und eine Pflicht.
import { api } from '/kit/js/api.js';
import { $, html, render } from '/kit/js/dom.js';

const KEY = 'quiz_entwurf';
const PENALTIES = 'strafen';
let open = null; // Nummer der Kategorie, 'strafen' oder null für die Übersicht

// Entwürfe überleben Neuladen und ein gesperrtes Handy.
const drafts = () => { try { return JSON.parse(sessionStorage.getItem(KEY)) || {}; } catch { return {}; } };
const keep = (all) => { try { sessionStorage.setItem(KEY, JSON.stringify(all)); } catch { /* dann eben ohne */ } };

/** Neues Spiel, neue Zettel. */
export const forgetDrafts = () => keep({});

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
      <p class="body-copy">${s.ready ? 'Sobald alle so weit sind, geht es los. Bis dahin kannst du noch etwas ändern.' : 'Es fehlt noch etwas.'}</p>
      <ul class="list">${list.map((i) => html`<li><button type="button" class="list-row" data-open="${i}">
        <span class="grow list-row-title">${i === PENALTIES ? 'Wahrheit und Pflicht' : s.tasks[i].category}</span>
        <span class="badge ${isDone(s, i) ? 'badge--done' : ''}">${isDone(s, i) ? 'Fertig' : 'Offen'}</span></button></li>`)}</ul>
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
  const saved = drafts()[open];
  if (open === PENALTIES) {
    const p = saved ?? s.penalties;
    render(root, html`<div data-writing><form class="stack">
      <p class="meta-label">${step}</p>
      <h1 class="section-title">Wahrheit und Pflicht</h1>
      <p class="body-copy">Das trifft jemand anderen, der eine Frage falsch hat. Wer kneift, trinkt.</p>
      <div class="field"><label for="truth">Wahrheit: eine Frage, die man ehrlich beantworten muss</label><textarea class="textarea" id="truth" required maxlength="160" placeholder="Was war 2026 dein peinlichster Moment?">${p.truth}</textarea></div>
      <div class="field"><label for="dare">Pflicht: etwas, das man machen muss</label><textarea class="textarea" id="dare" required maxlength="160" placeholder="Tanze 20 Sekunden ohne Musik.">${p.dare}</textarea></div>
      <button class="btn btn--primary is-big">Speichern</button>
      <button type="button" class="btn is-big" data-back>Übersicht</button>
    </form></div>`);
  } else {
    const task = s.tasks[open];
    const q = saved ?? task.question ?? { title: '', options: ['', '', '', ''], correct: 0 };
    render(root, html`<div data-writing><form class="stack">
      <p class="meta-label">${step}</p>
      <h1 class="section-title">${task.category}</h1>
      ${task.hint ? html`<p class="body-copy">${task.hint}</p>` : ''}
      <div class="field"><label for="title">Deine Frage</label><textarea class="textarea" id="title" required maxlength="160">${q.title}</textarea></div>
      <fieldset class="field"><legend>Vier Antworten, markiere die richtige</legend>
        <div class="stack stack--tight">${q.options.map((o, i) => html`<div class="write-option">
          <label class="radio-box"><input type="radio" name="correct" value="${i}" ${q.correct === i ? html`checked` : ''} aria-label="Antwort ${i + 1} ist richtig"></label>
          <input class="input" data-option aria-label="Antwort ${i + 1}" placeholder="Antwort ${i + 1}" required maxlength="60" autocomplete="off" value="${o}"></div>`)}</div>
      </fieldset>
      <button class="btn btn--primary is-big">Speichern</button>
      <button type="button" class="btn is-big" data-back>Übersicht</button>
    </form></div>`);
  }
  scrollTo(0, 0);

  const form = $('form', root);
  const mine = open;
  const read = () => (mine === PENALTIES
    ? { truth: $('#truth', form).value, dare: $('#dare', form).value }
    : { title: $('#title', form).value, options: [...form.querySelectorAll('[data-option]')].map((i) => i.value), correct: Number($('[name="correct"]:checked', form).value) });
  form.addEventListener('input', () => keep({ ...drafts(), [mine]: read() }));
  $('[data-back]', form).addEventListener('click', () => { open = null; draw(root, s, send); });
  form.addEventListener('submit', async (e) => {
    e.preventDefault();
    const body = read();
    const ok = await send(e.submitter, () => (mine === PENALTIES ? api.post('/mit/api/strafen', body) : api.post('/mit/api/frage', { slot: mine, ...body })));
    if (!ok || !form.isConnected) return;
    const all = drafts();
    delete all[mine];
    keep(all);
    // Der neue Stand vom Server kommt vielleicht erst gleich, hier gilt er schon.
    if (mine === PENALTIES) s.penalties = body; else s.tasks[mine].question = body;
    s.ready = nextOpen(s) === null;
    open = nextOpen(s);
    draw(root, s, send);
  });
}
