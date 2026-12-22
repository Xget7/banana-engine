const longest = 1536;
const largest = 1_500_000;
const readable = /^image\/(?:png|jpeg|webp|gif)$/;

export const imageTypes = 'image/png,image/jpeg,image/webp,image/gif';
export const pastedImages = (data) =>
  data.types.includes('text/plain')
    ? []
    : [...data.files].filter(({ type }) => readable.test(type));

export async function readImage(file) {
  if (!readable.test(file.type)) throw Error('Unsupported image');
  const picture = await createImageBitmap(file);
  const scale = Math.min(1, longest / Math.max(picture.width, picture.height));
  const canvas = document.createElement('canvas');
  canvas.width = Math.max(1, Math.round(picture.width * scale));
  canvas.height = Math.max(1, Math.round(picture.height * scale));
  const paint = canvas.getContext('2d');
  paint.fillStyle = 'white';
  paint.fillRect(0, 0, canvas.width, canvas.height);
  paint.drawImage(picture, 0, 0, canvas.width, canvas.height);
  picture.close();
  for (const quality of [0.9, 0.75, 0.5]) {
    const url = canvas.toDataURL('image/jpeg', quality);
    if (url.length <= largest) return url;
  }
  throw Error('Image too large');
}
