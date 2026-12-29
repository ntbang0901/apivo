export type Path = (string | number)[];

const NAME = /^[\p{L}_][\p{L}\p{N}_]*$/u;
const quoted = (name: string) =>
  `'${name.replace(/[\\']/g, '\\$&').replace(/\n/g, '\\n').replace(/\r/g, '\\r').replace(/\t/g, '\\t')}'`;

/** Steps inward, writable both in JSONPath and in JavaScript. */
export const steps = (path: Path): string =>
  path
    .map((part) => {
      if (typeof part === 'number') return `[${part}]`;
      return NAME.test(part) ? `.${part}` : `[${quoted(part)}]`;
    })
    .join('');

/** The form `$.items[3].price`, pasteable into the filter box and into `{{$response(…)}}`. */
export const jsonPath = (path: Path): string => `$${steps(path)}`;
