/** Màu trong không gian OKLCH: đổi độ sáng mà sắc màu mắt nhìn thấy vẫn giữ nguyên. */
export interface Lch {
  /** 0 là đen, 1 là trắng. */
  light: number;
  /** 0 là xám. Màu rực nhất trên màn hình thường khoảng 0.3. */
  chroma: number;
  /** Radian. */
  hue: number;
}

type Rgb = [number, number, number];

const toLinear = (part: number) =>
  part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
const fromLinear = (part: number) =>
  part <= 0.0031308 ? part * 12.92 : 1.055 * part ** (1 / 2.4) - 0.055;

/** `#rrggbb` thành ba phần tuyến tính. */
function readHex(hex: string): Rgb {
  const part = (from: number) => toLinear(Number.parseInt(hex.slice(from, from + 2), 16) / 255);
  return [part(1), part(3), part(5)];
}

const writeHex = (rgb: Rgb) =>
  `#${rgb
    .map((part) => Math.round(Math.min(1, Math.max(0, fromLinear(Math.max(0, part)))) * 255))
    .map((part) => part.toString(16).padStart(2, '0'))
    .join('')}`;

export function toLch(hex: string): Lch {
  const [r, g, b] = readHex(hex);
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const a = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const bb = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return {
    light: 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    chroma: Math.hypot(a, bb),
    hue: Math.atan2(bb, a),
  };
}

function toRgb({ light, chroma, hue }: Lch): Rgb {
  const a = chroma * Math.cos(hue);
  const b = chroma * Math.sin(hue);
  const l = (light + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (light - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (light - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ];
}

const isShown = (rgb: Rgb) => rgb.every((part) => part >= -0.0005 && part <= 1.0005);

/** Màn hình không hiện được màu rực tới vậy thì bớt rực, giữ nguyên độ sáng và sắc màu. */
export function toHex(color: Lch): string {
  if (isShown(toRgb(color))) return writeHex(toRgb(color));
  const chroma = search(0, color.chroma, (chroma) => isShown(toRgb({ ...color, chroma })));
  return writeHex(toRgb({ ...color, chroma }));
}

/** Số lớn nhất trong khoảng còn thỏa `fits`, khi mọi số nhỏ hơn nó đều thỏa. */
function search(low: number, high: number, fits: (value: number) => boolean): number {
  let [from, to] = [low, high];
  for (let step = 0; step < 20; step++) {
    const middle = (from + to) / 2;
    if (fits(middle)) from = middle;
    else to = middle;
  }
  return from;
}

/** Độ sáng theo WCAG, dùng để tính độ tương phản. */
export function luminance(hex: string): number {
  const [r, g, b] = readHex(hex);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** Từ 1 tới 21. Chữ thường cần ít nhất 4.5. */
export function contrast(one: string, two: string): number {
  const [low = 0, high = 0] = [luminance(one), luminance(two)].toSorted((a, b) => a - b);
  return (high + 0.05) / (low + 0.05);
}

/** Màu mang sắc của `hue` mà sáng đúng bằng `base`, nên chữ nằm trên nó vẫn rõ như cũ. */
export function recolor(base: string, hue: number, chroma: number): string {
  const wanted = luminance(base);
  const light = search(0, 1, (light) => luminance(toHex({ light, chroma, hue })) <= wanted);
  return toHex({ light, chroma, hue });
}

/** Đẩy về phía tối hoặc sáng tới khi đủ tương phản với mọi nền. Đủ rồi thì giữ nguyên. */
export function readable(
  color: string,
  backgrounds: string[],
  toward: 'dark' | 'light',
  least = 4.5,
): string {
  const step = toward === 'dark' ? -0.005 : 0.005;
  const lch = toLch(color);
  const isClear = (hex: string) => backgrounds.every((back) => contrast(hex, back) >= least);
  let found = color;
  for (let { light } = lch; !isClear(found) && light >= 0 && light <= 1; light += step) {
    found = toHex({ ...lch, light });
  }
  return found;
}
