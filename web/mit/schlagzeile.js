// Schlagzeilen am Handy: ein eigenes Foto zu einer reißerischen Überschrift, und am Abend Daumen hoch oder runter.
import { api } from '/kit/js/api.js';
import { $, render } from '/kit/js/dom.js';
import { from } from './avatar.js';
import { photoField } from './foto.js';
import { here } from './platz.js';
import { html, t } from './sprache.js';

/**
 * Das Formular beim Schreiben. draft: { get, set } für den Entwurf. onSaved(schlagzeile) nach dem Speichern, onBack() zur Übersicht.
 */
export function headlineForm({ root, headline, alcohol, step, draft, send, onSaved, onBack }) {
  const now = { image: headline.image, text: headline.text, ...draft.get() };
  let { image } = now;
  render(root, html`<div data-writing><form class="stack">
    <p class="meta-label">${step}: dein Foto zur Schlagzeile</p>
    <h1 class="headline" data-headline>${headline.title}</h1>
    <button type="button" class="btn" data-redraw>Andere Schlagzeile</button>
    <p class="body-copy">Such ein eigenes Foto aus, das dazu passt. Am Abend kommt es groß auf den Bildschirm, und alle geben Daumen hoch oder runter. Gefällt es, bekommst du Punkte. ${alcohol ? t('Sonst trinkst du.') : t('Sonst wartet eine kleine Aufgabe.')}</p>
    <input type="file" accept="image/*" id="headline-photo" hidden>
    <div class="stack stack--tight" data-photo></div>
    <p class="hint">Bitte keine Nacktbilder. Zeig andere nur, wenn es für sie okay ist.</p>
    <div class="field"><label for="caption">Dein Text dazu (freiwillig)</label><textarea class="textarea" id="caption" maxlength="120" placeholder="Drei Uhr nachts, und niemand bereut etwas.">${now.text}</textarea></div>
    <button class="btn btn--primary is-big">Speichern</button>
    <button type="button" class="btn is-big" data-back>Übersicht</button>
  </form></div>`);
  const form = $('form', root);
  const read = () => ({ image, text: $('#caption', form).value });
  const remember = () => draft.set(read());
  form.addEventListener('input', remember);
  photoField({ form, input: $('#headline-photo', form), add: t('Foto aussuchen'), alt: t('Dein Foto zur Schlagzeile'), get: () => image, set: (id) => { image = id; remember(); }, send });
  $('[data-back]', form).addEventListener('click', onBack);
  $('[data-redraw]', form).addEventListener('click', (e) => send(e.target, async () => {
    headline.title = (await api.post(here('/mit/api/schlagzeile/neu'))).title;
    $('[data-headline]', form).textContent = headline.title;
  }));
  form.addEventListener('submit', async (e) => {
    e.preventDefault();
    const body = read();
    const ok = await send(e.submitter, async () => {
      if (!body.image) throw new Error(t('Es fehlt noch dein Foto.'));
      await api.post(here('/mit/api/schlagzeile'), body);
    });
    if (ok && form.isConnected) onSaved({ ...headline, ...body });
  });
}

const points = (n) => (n ? html`<p class="panel-title">${n > 0 ? '+' : ''}${n} Punkte</p>` : '');

/** glass(me): was gerade zu trinken oder zu tun ist. */
export const headlineViews = (glass) => ({
  schlagzeile: ({ headline: h }) => ({
    page: () => (h.mine ? html`<div class="stack center"><h1 class="section-title">Dein Foto</h1><p class="body-copy">Es ist gerade auf dem großen Bildschirm. Die anderen entscheiden, ob es etwas taugt.</p></div>`
      : html`<div class="stack"><h1 class="headline">${h.title}</h1><img class="photo" src="/mit/bild/${h.image}?gross=1" alt="Foto von ${h.name}">${h.text ? html`<p class="body-copy">${h.text}</p>` : ''}
        ${from({ author: { name: h.name, avatar: h.avatar, image: h.face } }, t('Foto von'))}<div class="answers votes" data-part="thumbs"></div></div>`),
    parts: h.mine ? {} : { thumbs: html`${[[true, t('Daumen hoch'), 3], [false, t('Daumen runter'), 0]].map(([up, label, color]) => html`<button type="button" class="option option--${color}" data-vote="${up ? 'ja' : 'nein'}" aria-pressed="${h.vote === up}"><span>${label}</span></button>`)}` },
  }),
  daumen: ({ headline: h, me, mate }) => ({
    page: () => {
      const title = h.up > h.down ? t('Daumen hoch') : h.down > h.up ? t('Daumen runter') : h.up ? t('Gleichstand') : t('Niemand hat abgestimmt');
      const kind = h.up > h.down ? 'right' : h.down > h.up ? 'wrong' : 'calm';
      if (h.mine) return html`<div class="stack"><div class="verdict verdict--${kind} stack stack--tight center"><h1 class="section-title">${title}</h1><p>${h.up} hoch, ${h.down} runter</p>${points(h.points)}</div><div class="center">${glass(me)}</div></div>`;
      return html`<div class="stack center"><h1 class="section-title">${title}</h1><p class="body-copy">${h.up} hoch, ${h.down} runter für ${h.name}</p>${me.joined ? html`<p class="body-copy">Das trifft dich zusammen mit ${mate}.</p>${glass(me)}` : ''}</div>`;
    },
  }),
});
