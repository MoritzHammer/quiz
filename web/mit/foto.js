// Fotos vom Handy verkleinern. Spart Datenvolumen, und das Original verlässt das Handy nie.

/** Das ganze Bild, die längere Seite höchstens size Pixel. */
export async function shrink(file, { size }) {
  const img = Object.assign(new Image(), { src: URL.createObjectURL(file) });
  try {
    await img.decode();
    const { naturalWidth: w, naturalHeight: h } = img;
    const scale = Math.min(1, size / Math.max(w, h));
    const canvas = Object.assign(document.createElement('canvas'), { width: Math.round(w * scale), height: Math.round(h * scale) });
    canvas.getContext('2d').drawImage(img, 0, 0, canvas.width, canvas.height);
    return await new Promise((done, fail) => { canvas.toBlob((blob) => (blob ? done(blob) : fail(new Error())), 'image/jpeg', 0.85); });
  } catch {
    throw new Error('Dieses Bild lässt sich nicht lesen. Nimm ein anderes.');
  } finally { URL.revokeObjectURL(img.src); }
}
