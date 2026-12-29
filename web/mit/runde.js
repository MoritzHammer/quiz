// Ansichten am Handy für alles, was man zu mehreren macht: Teams, Trinkpartner, Wetten, Beweisfotos.
import { api } from '/kit/js/api.js';
import { $ } from '/kit/js/dom.js';
import { haptic } from '/kit/js/touch.js';
import { toast } from '/kit/js/ui.js';
import { chip, picture, teamName } from './avatar.js';
import { shrink } from './foto.js';
import { countdown } from './live.js';
import { either, partnerName, sipsText } from './worte.js';
import { here } from './platz.js';
import { html, t } from './sprache.js';

const waiting = (title, text) => html`<div class="stack center"><h1 class="section-title">${title}</h1><p class="body-copy">${text}</p></div>`;

/** Ergebnis der Wette, steht unter der Auswertung. */
export const betResult = ({ bet }) => (bet ? html`<p class="panel-title">${bet.won ? t`Wette gewonnen: +${bet.stake}` : t`Wette verloren: ${bet.stake} Punkte weg`}</p>` : '');

export const groupViews = (root) => ({
  teams: (s) => ({
    page: () => html`<div class="stack"><div class="option option--${s.me.team} team-badge"><h1 class="section-title">${teamName(s.me.team)}</h1></div>
      <p class="body-copy">${s.mates.length ? t('Mit dir spielen:') : t('Du spielst allein in deinem Team.')}</p><div class="seats">${s.mates.map((m) => chip(m))}</div></div>`,
    more: String(s.mates.length),
  }),
  partner: (s) => ({
    page: () => (s.mate ? waiting(t`Du und ${s.mate}`, either('Ihr seid Trinkpartner. Trinkt einer von euch, trinkt der andere mit.', 'Ihr seid Partner. Hat einer von euch eine Aufgabe, bekommt der andere auch eine.')) : waiting(partnerName(), t('Diesmal trifft es zwei andere.'))),
    after: (fresh) => { if (fresh && s.mate) haptic('press'); },
  }),
  wette: (s) => {
    const { mine, stake, stakes, estimate, poll } = s.bet;
    if (mine) return { page: () => waiting(t('Keine Wette für dich'), t('Gleich kommt deine eigene Frage.')) };
    return {
      page: () => html`<div class="stack"><div class="timer" data-timer><span class="big-number" data-seconds></span><div class="timer-bar"><span></span></div></div>
        <h1 class="section-title">${poll ? t('Weißt du, wen alle wählen?') : t('Schaffst du die nächste Frage?')}</h1><p class="body-copy">${poll ? t('Gleich wird abgestimmt. Du gewinnst, wenn du für die Person mit den meisten Stimmen bist.') : estimate ? t('Es ist eine Schätzfrage. Du gewinnst, wenn du zur besseren Hälfte gehörst.') : t('Richtig heißt: Dein Einsatz kommt obendrauf. Falsch heißt: Er ist weg.')}</p>
        <div class="stakes" data-part="stakes"></div></div>`,
      parts: {
        stakes: stake === null ? html`${stakes.map((n) => html`<button type="button" class="btn is-big" data-stake="${n}" ${n > s.me.score ? html`disabled` : ''}>${n ? t`${n} Punkte` : t('Lieber nicht')}</button>`)}` : html`<p class="panel-title">${stake ? t`Du setzt ${stake} Punkte` : t('Du wettest nicht')}</p>`,
      },
      after: (fresh) => { if (fresh) countdown($('[data-timer]', root), s); },
    };
  },
  rangliste: (s) => ({
    page: () => html`<div class="stack center"><span class="big-face">${picture(s.me)}</span><h1 class="section-title">Platz ${s.me.rank} von ${s.me.of}</h1><p class="panel-title">${s.me.score} Punkte</p>
      ${s.me.task_now || s.me.sips_now ? html`<p class="body-copy">Dein Team war das schwächste:</p><p class="dare-text">${s.me.task_now || t`Trinkt ${s.me.sips_now === 1 ? t('einen Schluck') : sipsText(s.me.sips_now)}. Prost!`}</p>` : ''}${s.water ? html`<p class="body-copy">Zeit für ein Glas Wasser.</p>` : ''}</div>`,
  }),
  diashow: () => ({ page: () => waiting(t('Beweisfotos'), t('Schau auf den großen Bildschirm.')) }),
});

/** Knopf für ein Beweisfoto. Die Kamera öffnet sich gleich. */
export const proofButton = () => html`<button type="button" class="btn is-big" data-shoot>Beweisfoto machen</button><input type="file" accept="image/*" capture="environment" hidden data-proof>`;

/** Lädt das Foto hoch. Der Schritt gehört zur Pflicht, bei der die Kamera aufging. */
export async function sendProof(input, step) {
  const [file] = input.files;
  if (!file) return;
  const label = input.previousElementSibling;
  label.disabled = true;
  label.textContent = t('Wird geschickt …');
  try {
    await api.post(here(`/mit/api/beweis/${step}`), await shrink(file, { size: 1600 }));
    label.textContent = t('Foto ist da');
    haptic('success');
  } catch (err) {
    label.textContent = t('Beweisfoto machen');
    toast(err.message, { kind: 'error' });
  } finally { input.value = ''; label.disabled = false; }
}
