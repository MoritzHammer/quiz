// Beitreten mit PIN, aus der Liste der laufenden Quizze. Hinter dem # steht die Nummer des Aushangs, nicht der Code.
import { api } from '/kit/js/api.js';
import { $, render } from '/kit/js/dom.js';
import { initTheme } from '/kit/js/theme.js';
import { haptic } from '/kit/js/touch.js';
import { toast } from '/kit/js/ui.js';
import { showLook } from './look.js';
import { quizName, showName } from './name.js';
import { html, setLang, t } from './sprache.js';

initTheme();
const root = $('#view-root');
const path = () => `/mit/api/aushang/${encodeURIComponent(location.hash.slice(1) || 'keiner')}`;

async function start() {
  try {
    const quiz = await api.get(path());
    setLang(quiz.lang);
    showName(quiz.name, t('PIN eingeben'));
    showLook(quiz);
    render(root, html`<form class="stack"><h1 class="section-title">${quizName(quiz.name)}</h1>
      <p class="body-copy">Die PIN bekommst du von der Person, die das Quiz leitet.</p>
      <div class="field"><label for="pin">PIN</label><input class="input code-input" id="pin" required inputmode="numeric" pattern="[0-9]{4,8}" minlength="4" maxlength="8" autocomplete="off"></div>
      <button class="btn btn--primary is-big">Weiter</button></form>`);
    $('form', root).addEventListener('submit', async (e) => {
      e.preventDefault();
      e.submitter.disabled = true;
      try {
        const { code } = await api.post(path(), { pin: $('#pin', root).value });
        location.replace(`/mit/index.html#${code}`);
      } catch (err) {
        e.submitter.disabled = false;
        if (err.status === 404) { start(); return; }
        toast(t(err.message), { kind: 'error' });
        haptic('error');
        $('#pin', root).select();
      }
    });
  } catch (err) {
    render(root, html`<div class="state-box"><h1 class="section-title">${err.status === 404 ? t('Nicht mehr da') : t('Keine Verbindung')}</h1><p class="body-copy">${err.status === 404 ? t('Dieses Quiz ist vorbei oder steht nicht mehr in der Liste.') : t(err.message)}</p><button type="button" class="btn" data-again>Noch einmal versuchen</button></div>`);
    $('[data-again]', root).addEventListener('click', start);
  }
}
addEventListener('hashchange', start);
start();
