// Duell am Handy: ein großer Knopf, der mitzählt und den Stand alle 300 ms meldet.
import { api } from '/kit/js/api.js';
import { $ } from '/kit/js/dom.js';
import { countdown, serverNow } from './live.js';
import { here } from './platz.js';
import { html } from './sprache.js';

export const duelView = (s, root) => ({
  page: () => html`<div class="stack center"><div class="timer" data-timer><span class="big-number" data-seconds></span><div class="timer-bar"><span></span></div></div>
    <h1 class="section-title">Tipp, so schnell du kannst</h1><button type="button" class="tap option option--0" data-tap disabled><span class="phone-clock" data-count>0</span></button></div>`,
  after: (fresh) => { if (fresh) run(root, s); },
});

function run(root, s) {
  const btn = $('[data-tap]', root);
  // Nach dem Neuladen geht es beim letzten Stand weiter.
  let taps = s.duel.taps;
  let sent = taps;
  const show = () => { $('[data-count]', btn).textContent = String(taps); };
  show();
  countdown($('[data-timer]', root), s, () => { btn.disabled = false; });
  // pointerdown statt click: zählt jeden Finger sofort, und Zoomen per Doppeltipp stört nicht.
  btn.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    if (btn.disabled || serverNow() >= s.ends_at) return;
    taps++;
    show();
  });
  const timer = setInterval(() => {
    const over = serverNow() >= s.ends_at;
    if (over) btn.disabled = true;
    if (taps !== sent) {
      const now = taps;
      // Geht eine Meldung verloren, trägt die nächste den ganzen Stand.
      api.post(here('/mit/api/duell'), { step: s.step, taps: now }).then(() => { sent = now; }).catch(() => {});
    }
    if (!btn.isConnected || (over && taps === sent)) clearInterval(timer);
  }, 300);
}
