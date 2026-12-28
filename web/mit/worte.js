// Was es heißt zu verlieren: trinken, oder in einem Quiz ohne Trinken eine kleine Aufgabe.
let dry = false;

/** Gilt für alle Texte danach. Jeder neue Stand vom Server sagt es an. */
export const setDry = (on) => { dry = Boolean(on); };
/** Der Text für ein Quiz mit Trinken oder der für eines ohne. */
export const either = (wet, without) => (dry ? without : wet);

export const sipsText = (n) => `${n} ${n === 1 ? 'Schluck' : 'Schlucke'}`;
const TASK = 'eine kleine Aufgabe';
/** Eine Person: „trinkt 2 Schlucke“. */
export const pays = (n) => either(`trinkt ${sipsText(n).replace(/^1 /, 'einen ')}`, `bekommt ${TASK}`);
/** Mehrere: „trinken 2 Schlucke“. */
export const pay = (n) => either(`trinken ${sipsText(n).replace(/^1 /, 'einen ')}`, `bekommen ${TASK}`);
export const partnerName = () => either('Trinkpartner', 'Partner');
