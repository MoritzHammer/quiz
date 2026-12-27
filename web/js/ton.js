// Geräusche für den großen Bildschirm. Der Browser erzeugt sie selbst, es gibt keine Dateien.
const KEY = 'quiz_ton';
let ctx = null;

export const isLoud = () => { try { return localStorage.getItem(KEY) !== 'aus'; } catch { return true; } };
export const setLoud = (on) => { try { localStorage.setItem(KEY, on ? 'an' : 'aus'); } catch { /* dann eben nur bis zum Neuladen */ } };

/** Browser erlauben Ton erst nach dem ersten Druck auf die Seite. */
export function unlock(signal) {
  const wake = () => {
    try { ctx ??= new AudioContext(); ctx.resume(); } catch { ctx = null; }
  };
  for (const type of ['pointerdown', 'keydown']) document.addEventListener(type, wake, { signal });
}

const ready = () => ctx?.state === 'running' && isLoud();

function shape(node, at, length, volume) {
  const gain = ctx.createGain();
  gain.gain.setValueAtTime(0.0001, at);
  gain.gain.exponentialRampToValueAtTime(volume, at + 0.01);
  gain.gain.exponentialRampToValueAtTime(0.0001, at + length);
  node.connect(gain).connect(ctx.destination);
}

function tone(pitch, { wait = 0, length = 0.15, volume = 0.2, type = 'triangle', slide = pitch } = {}) {
  const at = ctx.currentTime + wait;
  const osc = new OscillatorNode(ctx, { type, frequency: pitch });
  osc.frequency.exponentialRampToValueAtTime(slide, at + length);
  shape(osc, at, length, volume);
  osc.start(at);
  osc.stop(at + length);
}

function noise({ wait = 0, length = 0.1, volume = 0.2, pitch = 1500, type = 'bandpass' } = {}) {
  const at = ctx.currentTime + wait;
  const buffer = ctx.createBuffer(1, Math.ceil(ctx.sampleRate * length), ctx.sampleRate);
  const data = buffer.getChannelData(0);
  for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;
  const source = new AudioBufferSourceNode(ctx, { buffer });
  const filter = new BiquadFilterNode(ctx, { type, frequency: pitch });
  source.connect(filter);
  shape(filter, at, length, volume);
  source.start(at);
}

const sounds = {
  /** Die letzten Sekunden. */
  tick: () => tone(1100, { length: 0.05, volume: 0.15, type: 'square' }),
  start: () => { tone(440); tone(660, { wait: 0.12, length: 0.3 }); },
  solution: () => { for (const [i, p] of [523, 659, 784].entries()) tone(p, { wait: i * 0.09, length: 0.35 }); },
  drum: () => { tone(150, { length: 0.25, volume: 0.6, type: 'sine', slide: 50 }); noise({ length: 0.12, volume: 0.15 }); },
  /** Trommelwirbel, seconds lang und immer lauter. */
  roll: (seconds = 1) => { for (let t = 0; t < seconds; t += 0.055) noise({ wait: t, length: 0.06, volume: 0.06 + 0.2 * (t / seconds), pitch: 900 }); },
  cheer: () => {
    for (const [i, p] of [523, 659, 784, 1047].entries()) tone(p, { wait: i * 0.13, length: i === 3 ? 0.9 : 0.2, volume: 0.25 });
    // Jubel: viele Stimmen sind fast Rauschen, dazu Pfiffe und Klatschen.
    noise({ wait: 0.4, length: 3, volume: 0.25, pitch: 1000 });
    for (let i = 0; i < 5; i++) tone(1500 + Math.random() * 600, { wait: 0.5 + Math.random() * 1.6, length: 0.35, volume: 0.05, type: 'sine', slide: 2600 });
    for (let i = 0; i < 70; i++) noise({ wait: 0.4 + Math.random() * 2.8, length: 0.03, volume: 0.15, pitch: 2200 });
  },
};

export function play(name, ...args) {
  if (ready()) sounds[name](...args);
}
