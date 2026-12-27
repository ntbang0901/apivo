/**
 * Tính sẵn đường nét cho chuyển động tên thành dấu, để lúc mở app không phải đo gì. Chạy lại sau khi
 * đổi dấu hay đổi chữ:
 *
 *     node src/brand/makeNaming.ts
 */
import { readFileSync, writeFileSync } from 'node:fs';
import { GLYPHS } from './glyphs.ts';
import { INSET, LETTER_SCALE, ROUNDING, SHRINK, STAGE_TILE, STROKE } from './shape.ts';

type Point = [number, number];

/** Sáu chỗ tương ứng nhau trên nét cọ và trên chữ v nằm ngang, đi cùng một chiều. */
const ON_MARK: Point[] = [
  [2.945, 6.764],
  [9.345, 1.745],
  [28.982, 14.691],
  [6.4, 29.891],
  [4.6, 23.6],
  [22.909, 14.582],
];
const ON_V: Point[] = [
  [43.2, -55],
  [56.4, -55],
  [30.05, 0],
  [3.6, -55],
  [16.7, -55],
  [30.1, -10.3],
];
/** Số điểm giữa hai chỗ tương ứng. */
const BETWEEN = 16;
/** Số tia quét quanh tâm cho chữ o và ô cam. */
const RAYS = 72;

/** Đường vẽ thành dãy điểm sát nhau. Chỉ hiểu `M`, `L`, `Q`, `C`, `Z` viết hoa. */
function flatten(path: string): Point[] {
  const points: Point[] = [];
  let at: Point = [0, 0];
  let start: Point = [0, 0];
  for (const [, command, written = ''] of path.matchAll(/([MLQCZ])([^MLQCZ]*)/g)) {
    const numbers = written.match(/-?[\d.]+/g)?.map(Number) ?? [];
    const given: Point[] = [];
    for (let i = 0; i < numbers.length; i += 2) given.push([numbers[i] ?? 0, numbers[i + 1] ?? 0]);
    if (command === 'M') {
      start = at = given[0] ?? at;
      points.push(at);
      continue;
    }
    const nodes = [at, ...(command === 'Z' ? [start] : given)];
    for (let step = 1; step <= 48; step++) points.push(bezier(nodes, step / 48));
    at = nodes.at(-1) ?? at;
  }
  return points;
}

function bezier(nodes: Point[], t: number): Point {
  if (nodes.length === 1) return nodes[0] as Point;
  const next = nodes.slice(1).map((node, i): Point => {
    const [x, y] = nodes[i] as Point;
    return [x + (node[0] - x) * t, y + (node[1] - y) * t];
  });
  return bezier(next, t);
}

/** Chia đều từng đoạn nằm giữa hai mốc kề nhau của một đường kín. */
function alongMarks(path: string, marks: Point[]): Point[] {
  const line = flatten(path);
  const lengths = [0];
  for (let i = 1; i < line.length; i++) {
    const [a, b] = [line[i - 1] as Point, line[i] as Point];
    lengths.push((lengths[i - 1] ?? 0) + Math.hypot(b[0] - a[0], b[1] - a[1]));
  }
  const total = lengths.at(-1) ?? 0;
  const pointAt = (length: number): Point => {
    const i = Math.max(
      1,
      lengths.findIndex((one) => one >= length),
    );
    const [a, b] = [line[i - 1] as Point, line[i] as Point];
    const span = (lengths[i] ?? 0) - (lengths[i - 1] ?? 0);
    const part = span ? (length - (lengths[i - 1] ?? 0)) / span : 0;
    return [a[0] + (b[0] - a[0]) * part, a[1] + (b[1] - a[1]) * part];
  };
  const places = marks.map(([x, y]) => {
    const far = line.map(([a, b]) => Math.hypot(a - x, b - y));
    return lengths[far.indexOf(Math.min(...far))] ?? 0;
  });
  return places.flatMap((from, i) => {
    let to = places[(i + 1) % places.length] ?? 0;
    if (to <= from) to += total;
    return Array.from({ length: BETWEEN }, (_, j) =>
      pointAt((from + ((to - from) * j) / BETWEEN) % total),
    );
  });
}

/** Điểm của đường kín theo từng góc nhìn từ tâm, để hai hình bất kỳ có điểm ứng với nhau. */
function byAngle(points: Point[]): Point[] {
  return Array.from({ length: RAYS }, (_, i) => {
    const wanted = -Math.PI + (2 * Math.PI * i) / RAYS;
    const off = points.map(([x, y]) => Math.abs(Math.atan2(y, x) - wanted));
    return points[off.indexOf(Math.min(...off))] as Point;
  });
}

/** Ô nền bo góc, tâm ở gốc tọa độ. */
function tile(): string {
  const half = STAGE_TILE / 2;
  const radius = (ROUNDING / 32) * STAGE_TILE;
  const straight = half - radius;
  const handle = radius * 0.4477;
  const edge = half - handle;
  return (
    `M${-straight} ${-half}L${straight} ${-half}C${edge} ${-half} ${half} ${-edge} ${half} ${-straight}` +
    `L${half} ${straight}C${half} ${edge} ${edge} ${half} ${straight} ${half}` +
    `L${-straight} ${half}C${-edge} ${half} ${-half} ${edge} ${-half} ${straight}` +
    `L${-half} ${-straight}C${-half} ${-edge} ${-edge} ${-half} ${-straight} ${-half}Z`
  );
}

export function buildShapes(mark: string = STROKE) {
  const flat = (points: Point[]) => points.flat().map((one) => Math.round(one * 100) / 100);
  const onStage = ([x, y]: Point): Point => [(x - 30) * LETTER_SCALE, (y + 27.5) * LETTER_SCALE];
  const onTile = ([x, y]: Point): Point => {
    const place = (one: number) => ((INSET + one * SHRINK) / 32) * STAGE_TILE - STAGE_TILE / 2;
    return [place(x), place(y)];
  };
  const [outer = '', inner = ''] = GLYPHS.o.split('Z');
  return {
    /** Chữ v, tâm ở giữa chữ. */
    v: flat(alongMarks(GLYPHS.v, ON_V).map(onStage)),
    /** Nét cọ ở chỗ của nó trong ô cam, tâm ở giữa ô. */
    mark: flat(alongMarks(mark, ON_MARK).map(onTile)),
    outer: flat(byAngle(flatten(`${outer}Z`).map(onStage))),
    inner: flat(byAngle(flatten(`${inner}Z`).map(onStage))),
    tile: flat(byAngle(flatten(tile()))),
  };
}

if (process.argv[1]?.endsWith('makeNaming.ts')) {
  const file = new URL('./namingShapes.ts', import.meta.url);
  // Dòng đầu là chú thích ghi nguồn của file, giữ nguyên.
  const [header] = readFileSync(file, 'utf8').split('\n', 1);
  const lists = Object.entries(buildShapes()).map(([name, list]) => `  ${name}: [${list}],`);
  writeFileSync(file, [header, 'export const SHAPES = {', ...lists, '};', ''].join('\n'));
}
