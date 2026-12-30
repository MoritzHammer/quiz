// PIN zum Beitreten. Mit ihr steht das Quiz öffentlich in der Liste der laufenden Quizze.
import { api } from '/kit/js/api.js';
import { $, html } from '/kit/js/dom.js';
import { openModal, toast } from '/kit/js/ui.js';
import { here } from '/mit/platz.js';

/** attempt(work): führt aus, zeigt Fehler und sagt, ob es geklappt hat. */
export function openPin({ pin }, attempt) {
  const modal = openModal({
    title: 'Mit PIN beitreten lassen', size: 'small', focus: '#pin',
    body: html`<form class="stack"><div class="field"><label for="pin">PIN aus 4 bis 8 Ziffern</label><input class="input" id="pin" inputmode="numeric" pattern="[0-9]{4,8}" minlength="4" maxlength="8" autocomplete="off" title="4 bis 8 Ziffern" value="${pin}">
        <p class="hint">Mit PIN steht der Name des Quiz öffentlich unter „Laufende Quizze“ in deiner App-Übersicht, bis es vorbei ist. Beitreten kann dort nur, wer die PIN kennt. Leer heißt: Es steht nicht dort.</p></div>
      <div class="form-actions"><button class="btn btn--primary">Speichern</button></div></form>`,
  });
  $('form', modal.el).addEventListener('submit', async (e) => {
    e.preventDefault();
    const next = $('#pin', modal.el).value.trim();
    if (!await attempt(() => api.put(here('/api/spiel/pin'), { pin: next }))) return;
    modal.close();
    toast(next ? `Beitreten geht jetzt mit der PIN ${next}.` : 'Das Quiz steht nicht mehr in der Liste.');
  });
}
