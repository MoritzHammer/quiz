// Der Countdown: an Silvester, zu einem eigenen Moment oder gar nicht.
import { api } from '/kit/js/api.js';
import { $, html } from '/kit/js/dom.js';
import { openModal } from '/kit/js/ui.js';
import { here } from '/mit/platz.js';

/** Der nächste Jahreswechsel, hier in der Zeitzone des Bildschirms. */
export const newYear = () => new Date(new Date().getFullYear() + 1, 0, 1).getTime();

/** So will ein Feld für Tag und Uhrzeit seinen Wert, in der Zeitzone des Bildschirms. */
const local = (ms) => { const d = new Date(ms); return new Date(ms - d.getTimezoneOffset() * 60_000).toISOString().slice(0, 16); };

/** attempt(work): führt aus, zeigt Fehler und sagt, ob es geklappt hat. */
export function openCountdown({ midnight, wish, rules }, attempt) {
  const on = rules.midnight && midnight;
  const kind = !on ? 'aus' : midnight === newYear() ? 'silvester' : 'eigen';
  const options = [['silvester', 'An Silvester um Mitternacht'], ['eigen', 'Zu einem anderen Moment'], ['aus', 'Kein Countdown']];
  const modal = openModal({
    title: 'Countdown einstellen', size: 'small', focus: '#count-kind',
    body: html`<form class="stack"><p class="body-copy">Drei Minuten vorher hält das Spiel von selbst an und zählt herunter.</p>
      <div class="field"><label for="count-kind">Wann</label><select class="select" id="count-kind">${options.map(([key, label]) => html`<option value="${key}" ${key === kind ? html`selected` : ''}>${label}</option>`)}</select></div>
      <div class="field" data-own><label for="count-at">Tag und Uhrzeit</label><input class="input" id="count-at" type="datetime-local" required value="${kind === 'eigen' ? local(midnight) : ''}"></div>
      <div class="field" data-wish><label for="count-wish">Was dann groß da steht</label><input class="input" id="count-wish" maxlength="40" autocomplete="off" placeholder="Frohes neues Jahr!" value="${wish}"></div>
      <div class="form-actions"><button class="btn btn--primary">Speichern</button></div></form>`,
  });
  const [select, at] = ['#count-kind', '#count-at'].map((sel) => $(sel, modal.el));
  const sync = () => {
    at.disabled = select.value !== 'eigen';
    $('[data-own]', modal.el).hidden = at.disabled;
    $('[data-wish]', modal.el).hidden = select.value === 'aus';
  };
  sync();
  select.addEventListener('change', sync);
  $('form', modal.el).addEventListener('submit', async (e) => {
    e.preventDefault();
    const moment = { silvester: newYear(), eigen: new Date(at.value).getTime(), aus: null }[select.value];
    if (await attempt(() => api.put(here('/api/spiel/countdown'), { at: moment, wish: $('#count-wish', modal.el).value }))) modal.close();
  });
}
