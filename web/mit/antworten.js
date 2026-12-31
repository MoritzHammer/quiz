// Antworten zur Auswahl: beim Schreiben zwei bis vier, von denen auch mehrere richtig sein können, am Abend das Antippen.
import { $ } from '/kit/js/dom.js';
import { shape } from './avatar.js';
import { html, t } from './sprache.js';

const MOST = 4;

export const answerFields = ({ options, correct, also = [] }) => html`
  <fieldset class="field" data-when="wahl"><legend>Wie viele Antworten?</legend>
    <div class="seg-group is-wide">${[2, 3, 4].map((n) => html`<button type="button" data-count="${n}">${n}</button>`)}</div></fieldset>
  <label class="checkbox-row" data-when="wahl"><input type="checkbox" data-several ${also.length ? html`checked` : ''}><span>Mehrere Antworten sind richtig</span></label>
  <fieldset class="field" data-when="wahl"><legend data-legend></legend>
    <div class="stack stack--tight">${Array.from({ length: MOST }, (_, i) => html`<div class="write-option">
      <label class="radio-box"><input type="radio" name="correct" value="${i}" ${correct === i || also.includes(i) ? html`checked` : ''} aria-label="Antwort ${i + 1} ist richtig"></label>
      <textarea class="input" rows="1" data-option aria-label="Antwort ${i + 1}" placeholder="Antwort ${i + 1}" required maxlength="120" autocomplete="off">${options[i]}</textarea></div>`)}</div>
  </fieldset>`;

/** Verdrahtet die Felder. read() liefert, was davon in die Frage gehört, grow() passt die Höhe an, check() wirft, wenn etwas fehlt. */
export function bindAnswers(form, q) {
  let count = q.options.length || MOST;
  const rows = [...form.querySelectorAll('.write-option')];
  const fields = rows.map((r) => $('[data-option]', r));
  const marks = rows.map((r) => $('[name="correct"]', r));
  const several = $('[data-several]', form);
  // Mehrere Häkchen gibt es erst, wenn die Felder keine Radioknöpfe mehr sind.
  const start = [q.correct, ...(q.also ?? [])];
  const marked = () => marks.flatMap((m, i) => (m.checked && i < count ? [i] : []));

  const grow = () => {
    for (const el of fields) el.style.setProperty('--lines', 'auto');
    for (const el of fields) if (el.scrollHeight) el.style.setProperty('--lines', `${el.scrollHeight + el.offsetHeight - el.clientHeight}px`);
  };
  const sync = () => {
    const now = marked();
    for (const [i, row] of rows.entries()) {
      row.hidden = i >= count;
      fields[i].disabled = row.hidden;
      marks[i].type = several.checked ? 'checkbox' : 'radio';
    }
    // Eine Antwort ist immer markiert, bei nur einer richtigen genau eine.
    if (!several.checked) marks[now[0] ?? 0].checked = true;
    for (const b of form.querySelectorAll('[data-count]')) b.setAttribute('aria-pressed', String(Number(b.dataset.count) === count));
    $('[data-legend]', form).textContent = several.checked ? t('Markiere alle richtigen') : t('Markiere die richtige');
    grow();
  };
  sync();
  for (const [i, m] of marks.entries()) m.checked = start.includes(i);

  form.addEventListener('click', (e) => {
    const n = Number(e.target.closest('[data-count]')?.dataset.count);
    if (!n) return;
    count = n;
    sync();
    form.dispatchEvent(new Event('input'));
  });
  several.addEventListener('change', sync);
  // Lange Antworten brechen um, das Feld wächst mit. Eine neue Zeile gibt es nicht.
  for (const [i, el] of fields.entries()) {
    el.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); if (!rows[i + 1]?.hidden) fields[i + 1]?.focus(); } });
    el.addEventListener('input', grow);
  }
  return {
    grow,
    sync,
    read: () => { const [correct = 0, ...also] = marked(); return { options: fields.slice(0, count).map((f) => f.value), correct, also: several.checked ? also : [] }; },
    check: () => { if (several.checked && marked().length < 2) throw new Error('Markiere mindestens zwei richtige Antworten.'); },
  };
}

/** Was auf diesem Handy gerade angetippt ist. Es gilt vor dem Stand vom Server, der beim schnellen Tippen hinterherhinkt. */
let mine = { step: null, value: 0 };

/** Antwortknöpfe am Handy. Sind mehrere richtig, zählt jedes Antippen sofort, „Abschicken“ heißt nur: Auf mich muss niemand warten. */
export function choices({ step, question: { options, multi }, me: { answer, picked: sent } }) {
  if (multi && mine.step !== step) mine = { step, value: sent ?? 0 };
  const chosen = (i) => (multi ? Boolean(mine.value & (1 << i)) : answer === i);
  const done = answer !== null && answer === mine.value;
  const long = options.some((o) => o.length > 60) ? 'is-long' : '';
  const button = (o, i) => html`<button type="button" class="option option--${i} ${long} ${chosen(i) ? 'is-mine' : ''}" ${multi ? html`data-pick="${1 << i}" aria-pressed="${chosen(i)}"` : html`data-answer="${i}"`} disabled>${shape(i)}<span>${o}</span></button>`;
  return html`${multi ? html`<p class="body-copy">Punkte gibt es nur, wenn du genau alle richtigen antippst.</p>` : ''}${options.map(button)}
    ${multi ? html`<button type="button" class="btn ${done ? '' : 'btn--primary'} is-big" data-picks disabled>${done ? t('Abgeschickt') : t('Abschicken')}</button>` : ''}`;
}

let queue = Promise.resolve();
/** Merkt ein Antippen und schickt immer die neueste Auswahl, eine Anfrage nach der anderen. post(value) sendet. */
export function togglePick(btn, step, post) {
  if (mine.step !== step) mine = { step, value: 0 };
  mine.value ^= Number(btn.dataset.pick);
  const on = Boolean(mine.value & Number(btn.dataset.pick));
  btn.setAttribute('aria-pressed', String(on));
  btn.classList.toggle('is-mine', on);
  const send = btn.parentElement.querySelector('[data-picks]');
  send.textContent = t('Abschicken');
  send.classList.add('btn--primary');
  queue = queue.then(() => deliver(step, post));
}

/** Schickt die neueste Auswahl. Reißt die Verbindung ab, versucht es das gleich noch einmal, ein Nein vom Server gilt. */
async function deliver(step, post) {
  for (let tries = 0; mine.step === step && tries < 20; tries++) {
    try { return await post(mine.value); } catch (err) {
      if (!err.offline && err.status < 500) return null;
      await new Promise((done) => { setTimeout(done, 500); });
    }
  }
  return null;
}

/** Die Auswahl als Zahl, je Antwort ein Bit. Wartet, bis alles Angetippte unterwegs war. */
export async function picked() {
  await queue;
  if (!mine.value) throw new Error('Tippe erst die richtigen Antworten an.');
  return mine.value;
}
