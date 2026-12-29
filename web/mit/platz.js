// Um welches Quiz es geht. Ein Handy oder ein Bildschirm kann mehrere kennen, darum steht der Code in jeder Anfrage.
let code = '';

export const setCode = (next) => { code = next ?? ''; };
export const here = (path) => (code ? `${path}?code=${encodeURIComponent(code)}` : path);
export const currentCode = () => code;
