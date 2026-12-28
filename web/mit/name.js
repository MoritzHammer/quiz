// Name des Quiz: oben links, im Titel der Seite und in allem, was man verschickt. Ohne eigenen Namen heißt es „Quiz“.
import { $ } from '/kit/js/dom.js';

export const quizName = (name) => name || 'Quiz';

/** page: Titel der Seite im Browser. Ohne ihn bleibt der Titel, wie er ist. */
export function showName(name, page = '') {
  const text = quizName(name);
  const mark = $('.wordmark');
  // Der Rückblick hat keine Kopfzeile.
  if (mark) { mark.textContent = text; mark.classList.toggle('is-long', text.length > 14); }
  if (page) document.title = `${page} · ${text}`;
}
