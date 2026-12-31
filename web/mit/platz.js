// Um welches Quiz es geht. Ein Handy oder ein Bildschirm kann mehrere kennen, darum steht der Code in jeder Anfrage.
let code = '';

export const setCode = (next) => { code = next ?? ''; };
export const here = (path) => (code ? `${path}?code=${encodeURIComponent(code)}` : path);
export const currentCode = () => code;

let phone = false;
/** Ab jetzt steuert dieses Handy: Dieselben Fenster wie am großen Bildschirm gehen über den Weg ohne Anmeldung. */
export const byPhone = () => { phone = true; };
export const host = (path) => here(phone ? path.replace('/api/spiel', '/mit/api/leitung') : path);
