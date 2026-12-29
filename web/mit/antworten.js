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

/** Antwortknöpfe am Handy. Sind mehrere richtig, sammelt man erst und schickt dann ab. */
export function choices({ question: { options, multi }, me: { answer } }) {
  const mine = (i) => answer !== null && (multi ? Boolean(answer & (1 << i)) : answer === i);
  const long = options.some((o) => o.length > 60) ? 'is-long' : '';
  const button = (o, i) => html`<button type="button" class="option option--${i} ${long} ${mine(i) ? 'is-mine' : ''}" ${multi ? html`data-pick="${1 << i}" aria-pressed="${mine(i)}"` : html`data-answer="${i}"`} disabled>${shape(i)}<span>${o}</span></button>`;
  return html`${multi ? html`<p class="body-copy"><strong>Mehrere sind richtig.</strong> Punkte gibt es nur, wenn du genau alle richtigen antippst.</p>` : ''}${options.map(button)}
    ${multi && answer === null ? html`<button type="button" class="btn btn--primary is-big" data-picks disabled>Abschicken</button>` : ''}`;
}

/** Merkt ein Antippen, die Auswahl steckt in den Knöpfen. */
export const togglePick = (btn) => btn.setAttribute('aria-pressed', String(btn.getAttribute('aria-pressed') !== 'true'));

/** Die Auswahl als Zahl, je Antwort ein Bit. */
export function picked(root) {
  const value = [...root.querySelectorAll('[data-pick][aria-pressed="true"]')].reduce((sum, b) => sum + Number(b.dataset.pick), 0);
  if (!value) throw new Error('Tippe erst die richtigen Antworten an.');
  return value;
}
