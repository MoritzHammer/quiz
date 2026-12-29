// Das Admin-Handy lässt jemanden trinken: steht kurz über allem, damit es niemand überhört.
import { $, html, render } from '/kit/js/dom.js';
import { picture } from '/mit/avatar.js';
import { sipsText } from './regeln.js';
import { play } from './ton.js';

const SHOW_MS = 6000;

/** Zeigt jede neue Runde einmal. Was beim Öffnen schon da war, zählt nicht. */
export function dealer(host) {
  let seen = null;
  let step = null;
  let timer = null;
  const hide = () => { clearTimeout(timer); $('.deal', host)?.remove(); };
  host.addEventListener('click', (e) => { if (e.target.closest('.deal')) hide(); });
  return ({ deal, players, step: now }) => {
    // Wer weiterschaltet, hat es gelesen.
    if (now !== step) hide();
    step = now;
    const n = deal?.n ?? 0;
    const fresh = seen !== null && n > seen;
    seen = n;
    if (!fresh) return;
    hide();
    const [first, ...rest] = deal.glasses.map((g) => ({ ...g, player: players.find((p) => p.id === g.id) })).filter((g) => g.player);
    if (!first) return;
    const el = Object.assign(document.createElement('div'), { className: 'deal' });
    el.setAttribute('role', 'status');
    render(el, html`<p class="stage-lead">${deal.by} bestimmt</p><span class="stage-face">${picture(first.player)}</span>
      <p class="stage-huge">${first.player.name}${first.sips ? ` trinkt ${sipsText(first.sips)}` : ''}</p>${first.task ? html`<p class="stage-lead">${first.task}</p>` : ''}
      ${rest.map((g) => html`<p class="stage-lead">${g.player.name}${g.sips ? ' trinkt mit' : `: ${g.task}`}</p>`)}`);
    host.append(el);
    play('drum');
    timer = setTimeout(hide, SHOW_MS);
  };
}
