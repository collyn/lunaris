// The picture of a computer's covered screens (agent/src/cover.rs), as the
// administrator picks it: made no larger than a screen needs and sent as a
// JPEG in base64 (common::cover_image_of takes PNG or JPEG, 1.5 MB at most).

/** The largest picture sent (the agent's limit is 1.5 MB). */
export const MAX_COVER_BYTES = 1536 * 1024;

/** The size a picture is drawn at to fit within `max` (never larger). */
export function fitWithin(width: number, height: number, max: { width: number; height: number }): { width: number; height: number } {
  const scale = Math.min(1, max.width / width, max.height / height);
  return { width: Math.max(1, Math.round(width * scale)), height: Math.max(1, Math.round(height * scale)) };
}

/** The bytes a base64 text stands for. */
export const base64Bytes = (b64: string): number => Math.floor((b64.length * 3) / 4) - (b64.endsWith('==') ? 2 : b64.endsWith('=') ? 1 : 0);

/** A picture file as the agent takes it: base64 of a JPEG at most 2560x1440,
 *  smaller in quality until it fits. Rejects a file that is not a picture. */
export async function coverImageOf(file: File): Promise<{ base64: string; preview: string }> {
  const url = URL.createObjectURL(file);
  try {
    const image = await new Promise<HTMLImageElement>((resolve, reject) => {
      const img = new Image();
      img.onload = () => resolve(img);
      img.onerror = () => reject(new Error('not a picture'));
      img.src = url;
    });
    const size = fitWithin(image.naturalWidth, image.naturalHeight, { width: 2560, height: 1440 });
    const canvas = document.createElement('canvas');
    canvas.width = size.width;
    canvas.height = size.height;
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('no canvas');
    ctx.fillStyle = '#10141c';
    ctx.fillRect(0, 0, size.width, size.height);
    ctx.drawImage(image, 0, 0, size.width, size.height);
    for (const quality of [0.88, 0.8, 0.7, 0.6, 0.5]) {
      const dataUrl = canvas.toDataURL('image/jpeg', quality);
      const base64 = dataUrl.slice(dataUrl.indexOf(',') + 1);
      if (base64Bytes(base64) <= MAX_COVER_BYTES) return { base64, preview: dataUrl };
    }
    throw new Error('too large');
  } finally {
    URL.revokeObjectURL(url);
  }
}
