export type Path = (string | number)[];

const NAME = /^[\p{L}_][\p{L}\p{N}_]*$/u;
const quoted = (name: string) =>
  `'${name.replace(/[\\']/g, '\\$&').replace(/\n/g, '\\n').replace(/\r/g, '\\r').replace(/\t/g, '\\t')}'`;

const steps = (path: Path) =>
  path
    .map((part) => {
      if (typeof part === 'number') return `[${part}]`;
      return NAME.test(part) ? `.${part}` : `[${quoted(part)}]`;
    })
    .join('');

/** Dạng `$.items[3].price`, dán được vào ô lọc. */
export const jsonPath = (path: Path): string => `$${steps(path)}`;

/** Đoạn JavaScript đọc giá trị đó trong script sau response. */
export const accessor = (path: Path): string => `pm.response.json()${steps(path)}`;

/** Tên gần nhất trên đường đi, để đặt tên cho biến. */
export function lastName(path: Path): string {
  const name = path.findLast((part) => typeof part === 'string');
  return typeof name === 'string' ? name : '';
}

/** Tên cho biết giá trị có thể là bí mật, nên không được tự ghi nó vào file của workspace. */
export const soundsSecret = (name: string): boolean =>
  /token|secret|passw|pwd|api.?key|credential|authori[sz]ation|cookie|session|jwt|private|mat.?khau|mật.?khẩu/i.test(
    name,
  );
