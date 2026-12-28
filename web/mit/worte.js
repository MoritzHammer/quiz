// Was es heißt zu verlieren: trinken, oder in einem Quiz ohne Trinken eine kleine Aufgabe.
import { isEnglish, t } from './sprache.js';

let dry = false;

/** Gilt für alle Texte danach. Jeder neue Stand vom Server sagt es an. */
export const setDry = (on) => { dry = Boolean(on); };
/** Der Text für ein Quiz mit Trinken oder der für eines ohne. */
export const either = (wet, without) => t(dry ? without : wet);

export const sipsText = (n) => (isEnglish() ? `${n} ${n === 1 ? 'sip' : 'sips'}` : `${n} ${n === 1 ? 'Schluck' : 'Schlucke'}`);
const TASK = 'eine kleine Aufgabe';
const german = (n) => sipsText(n).replace(/^1 /, 'einen ');
/** Eine Person: „trinkt 2 Schlucke“. */
export const pays = (n) => (isEnglish() ? (dry ? 'gets a little task' : `drinks ${sipsText(n)}`) : dry ? `bekommt ${TASK}` : `trinkt ${german(n)}`);
/** Mehrere: „trinken 2 Schlucke“. */
export const pay = (n) => (isEnglish() ? (dry ? 'get a little task' : `drink ${sipsText(n)}`) : dry ? `bekommen ${TASK}` : `trinken ${german(n)}`);
export const partnerName = () => either('Trinkpartner', 'Partner');
