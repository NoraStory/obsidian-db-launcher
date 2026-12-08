/**
 * 液态玻璃的位移图生成。
 * 参考 Apple HIG 材质说明与 rdev/liquid-glass-react（MIT）的曲面思路：
 * 圆角边缘按 SDF 法线向内弯折，中心保持平坦，R/G 通道编码位移方向。
 */
export function buildDisplacementMap(
  width: number,
  height: number,
  radius: number,
  band: number,
): string {
  if (width < 4 || height < 4) return '';
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext('2d');
  if (!context) return '';

  const image = context.createImageData(width, height);
  const data = image.data;
  const hx = width / 2;
  const hy = height / 2;
  const r = Math.max(0, Math.min(radius, hx, hy));
  const edgeBand = Math.max(1, Math.min(band, Math.min(hx, hy)));

  for (let y = 0; y < height; y += 1) {
    const py = y + 0.5 - hy;
    const qy = Math.abs(py) - (hy - r);
    const apy = py >= 0 ? 1 : -1;

    for (let x = 0; x < width; x += 1) {
      const px = x + 0.5 - hx;
      const qx = Math.abs(px) - (hx - r);
      const apx = px >= 0 ? 1 : -1;

      const ox = Math.max(qx, 0);
      const oy = Math.max(qy, 0);
      const outside = Math.hypot(ox, oy);
      const sdf = outside + Math.min(Math.max(qx, qy), 0) - r;
      const index = (y * width + x) * 4;

      let nx = 0;
      let ny = 0;
      if (outside > 0.0001) {
        const gx = (apx * ox) / outside;
        const gy = (apy * oy) / outside;
        const length = Math.hypot(gx, gy) || 1;
        nx = gx / length;
        ny = gy / length;
      } else if (qx > qy) {
        nx = apx;
      } else {
        ny = apy;
      }

      // 只弯曲靠近边缘的窄带，中心完全平坦。
      const depth = Math.max(0, -sdf);
      const t = Math.max(0, Math.min(1, 1 - depth / edgeBand));
      const profile = t * t * (3 - 2 * t);
      const amount = profile * 127;

      data[index] = 128 - nx * amount;
      data[index + 1] = 128 - ny * amount;
      data[index + 2] = 128;
      data[index + 3] = 255;
    }
  }

  context.putImageData(image, 0, 0);
  return canvas.toDataURL('image/png');
}

export function supportsGlassRefraction(): boolean {
  if (typeof CSS === 'undefined' || typeof CSS.supports !== 'function') return false;
  return (
    CSS.supports('backdrop-filter', 'url(#liquid-glass)') ||
    CSS.supports('-webkit-backdrop-filter', 'url(#liquid-glass)')
  );
}

export function prefersReducedTransparency(): boolean {
  if (typeof window === 'undefined' || !window.matchMedia) return false;
  return window.matchMedia('(prefers-reduced-transparency: reduce)').matches;
}
