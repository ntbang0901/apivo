import type { Field } from '@/engine/api';

/** Cách viết một bảng thành chữ rồi đọc lại. Đi và về không mất gì, trừ khoảng trắng ở hai đầu. */
export interface TextFormat<R> {
  write(rows: R[]): string;
  /** `old` là bảng trước khi sửa, để giữ những thứ không hiện trong chữ như mô tả. */
  read(text: string, old: R[]): R[];
}

interface Named {
  name: string;
  enabled: boolean;
}

/** Mỗi dòng một cặp `tên: giá trị`, dòng đang tắt có `//` ở đầu. */
export function asLines<R extends Named>(
  valueIn: (row: R) => string | null,
  build: (value: string | null, known: R | undefined) => Omit<R, keyof Named>,
): TextFormat<R> {
  return {
    write: (rows) =>
      rows
        .filter((row) => row.name || valueIn(row))
        .map((row) => {
          const value = valueIn(row);
          const line = value === null ? row.name : `${row.name}: ${escapeLine(value)}`;
          return row.enabled ? line : `// ${line}`;
        })
        .join('\n'),
    read(text, old) {
      const left = [...old];
      return text
        .split('\n')
        .filter((line) => line.trim())
        .map((line) => {
          const off = /^\s*\/\/\s?/.exec(line);
          const { name, value } = splitLine(off ? line.slice(off[0].length) : line);
          const at = left.findIndex((row) => row.name === name);
          const [known] = at < 0 ? [] : left.splice(at, 1);
          return { ...build(value, known), name, enabled: !off } as R;
        });
    },
  };
}

export const fieldsAsText = asLines<Field>(
  ({ value }) => value,
  (value, known) => ({ value, description: known?.description ?? '' }),
);

function splitLine(line: string): { name: string; value: string | null } {
  // Tên kiểu `:authority` có dấu hai chấm ở ngay đầu.
  const at = line.indexOf(':', 1);
  if (at < 0) return { name: line.trim(), value: null };
  return { name: line.slice(0, at).trim(), value: unescapeLine(line.slice(at + 1).trim()) };
}

/** Dấu `\` chỉ phải viết đôi ở chỗ sẽ bị đọc nhầm, để đường dẫn và biểu thức chính quy còn dễ đọc. */
const escapeLine = (text: string) => text.replace(/\\(?=[\\n\n])/g, '\\\\').replace(/\n/g, '\\n');
const unescapeLine = (text: string) =>
  text.replace(/\\([\\n])/g, (_, char: string) => (char === 'n' ? '\n' : char));

/**
 * Chữ dán vào ô tên có phải là cả một bảng không: nhiều dòng `tên: giá trị`, hoặc hai cột chép từ
 * bảng tính.
 */
export function rowsFromPaste(text: string): Field[] | null {
  // Cả một khối JSON hay XML là nội dung, không phải bảng.
  if (/^\s*[{[<]/.test(text)) return null;
  const query = rowsFromQuery(text.trim());
  if (query) return query;
  const lines = text.split(/\r?\n/).filter((line) => line.trim());
  const tabbed = lines.every((line) => line.includes('\t'));
  if (lines.length < 2 && !tabbed) return null;
  if (tabbed && lines.length) {
    return lines.map((line) => {
      const [name = '', value = '', description = ''] = line.split('\t').map((cell) => cell.trim());
      return { name, value, description, enabled: true };
    });
  }
  return lines.every((line) => line.includes(':')) ? fieldsAsText.read(lines.join('\n'), []) : null;
}

interface PasteInto {
  /** Thay chỗ ô đang đứng bằng những dòng này. */
  insert: (rows: Field[]) => void;
  /** Đặt nguyên văn vào ô tên. */
  keep: (text: string) => void;
}

/** Dán vào ô tên đang trống. Trả về `false` khi đó là chữ thường, để ô tự nhận như mọi khi. */
export function pasteIntoName(text: string, { insert, keep }: PasteInto): boolean {
  const pasted = rowsFromPaste(text);
  if (pasted) insert(pasted);
  // Ô một dòng bỏ mất dấu xuống dòng khi dán; giữ nguyên văn để còn chuyển sang raw được.
  else if (text.includes('\n')) keep(text);
  else return false;
  return true;
}

const QUERY = /^[^=&\s?]+=[^&\s]*(&[^=&\s]+(=[^&\s]*)?)+$/;

/** `a=1&b=2`, có khi còn cả phần địa chỉ đứng trước dấu `?`. */
function rowsFromQuery(text: string): Field[] | null {
  const query = text.replace(/^[^?\s]*\?/, '');
  if (!QUERY.test(query)) return null;
  return query.split('&').map((pair) => {
    const [name = '', ...rest] = pair.split('=');
    return { name, value: rest.join('='), description: '', enabled: true };
  });
}
