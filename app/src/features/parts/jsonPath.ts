export type Path = (string | number)[];

const NAME = /^[\p{L}_][\p{L}\p{N}_]*$/u;
const quoted = (name: string) =>
  `'${name.replace(/[\\']/g, '\\$&').replace(/\n/g, '\\n').replace(/\r/g, '\\r').replace(/\t/g, '\\t')}'`;

/** Các bước đi vào trong, viết được cả trong JSONPath lẫn trong JavaScript. */
export const steps = (path: Path): string =>
  path
    .map((part) => {
      if (typeof part === 'number') return `[${part}]`;
      return NAME.test(part) ? `.${part}` : `[${quoted(part)}]`;
    })
    .join('');

/** Dạng `$.items[3].price`, dán được vào ô lọc và vào `{{$response(…)}}`. */
export const jsonPath = (path: Path): string => `$${steps(path)}`;
