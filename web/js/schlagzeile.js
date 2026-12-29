// Schlagzeilen auf dem großen Bildschirm: das Foto wie auf einer Titelseite, danach das Urteil.
import { chip, picture } from '/mit/avatar.js';
import { play } from './ton.js';
import { html, t } from '/mit/sprache.js';

const who = (s) => s.players.find((p) => p.id === s.headline.id) ?? { name: '', avatar: 0 };

/** glasses(s): wer deshalb trinkt. */
export const headlinePhases = (glasses) => ({
  schlagzeile: (s) => ({
    page: () => html`<div class="front"><img class="photo" src="/mit/bild/${s.headline.image}?gross=1" alt="Foto von ${who(s).name}">
      <div class="stack"><h1 class="headline">${s.headline.title}</h1>${s.headline.text ? html`<p class="stage-lead">${s.headline.text}</p>` : ''}
        <div class="row stage-text"><span>Foto von</span>${chip(who(s))}</div><p class="stage-text" data-part="voted"></p></div></div>`,
    parts: { voted: html`Daumen hoch oder runter? ${s.headline.voted} von ${s.headline.of} haben abgestimmt.` },
    after: () => play('drum'),
    next: t('Auflösen'), quiet: true,
  }),
  daumen: (s) => {
    const { up, down, points } = s.headline;
    const { name } = who(s);
    const title = up > down ? t`Daumen hoch für ${name}` : down > up ? t`Daumen runter für ${name}` : up ? t('Gleichstand') : t('Niemand hat abgestimmt');
    return {
      page: () => html`<div class="stage-middle"><span class="stage-face">${picture(who(s))}</span><h1 class="stage-title">${title}</h1>
        <div class="thumbs"><span class="option option--3">${up} hoch</span><span class="option option--0">${down} runter</span></div>
        ${points ? html`<p class="stage-lead">${points > 0 ? '+' : ''}${points} Punkte</p>` : ''}${glasses(s)}</div>`,
      after: () => play(up > down ? 'cheer' : 'solution'),
      next: t('Weiter'),
    };
  },
});
