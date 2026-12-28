// Wer mit dem Schreiben fertig ist und wer noch dabei ist, am Bildschirm und am Handy gleich.
import { chip } from './avatar.js';
import { html, t } from './sprache.js';

const group = (label, who, kind) => (who.length ? html`<div class="writers writers--${kind}"><p class="writers-title">${label} (${who.length})</p><div class="writers-people">${who.map((p) => chip(p))}</div></div>` : '');

/** Wer noch schreibt, steht oben: Um die geht es. */
export function writers(players) {
  const [open, done] = [players.filter((p) => !p.ready), players.filter((p) => p.ready)];
  return html`${group(done.length ? (open.length === 1 ? t('Schreibt noch') : t('Schreiben noch')) : t('Alle schreiben noch'), open, 'open')}${group(t('Fertig'), done, 'done')}`;
}
