import type { Field } from '@/engine/api';

/** Viết bảng thành chữ: mỗi dòng một cặp `tên: giá trị`, dòng đang tắt có `//` ở đầu. */
export function toBulk(rows: Field[]): string {
  return rows
    .filter(({ name, value }) => name || value)
    .map(({ name, value, enabled }) => {
      const line = value === null ? name : `${name}: ${value.replace(/\n/g, '\\n')}`;
      return enabled ? line : `// ${line}`;
    })
    .join('\n');
}

/** Đọc lại chữ người dùng sửa. Mô tả của dòng cùng tên được giữ. */
export function fromBulk(text: string, old: Field[] = []): Field[] {
  const left = [...old];
  return text
    .split('\n')
    .filter((line) => line.trim())
    .map((line) => {
      const off = /^\s*\/\/\s?/.exec(line);
      const { name, value } = splitLine(off ? line.slice(off[0].length) : line);
      const at = left.findIndex((row) => row.name === name);
      const [known] = at < 0 ? [] : left.splice(at, 1);
      return { name, value, description: known?.description ?? '', enabled: !off };
    });
}

function splitLine(line: string): { name: string; value: string | null } {
  // Tên kiểu `:authority` có dấu hai chấm ở ngay đầu.
  const at = line.indexOf(':', 1);
  if (at < 0) return { name: line.trim(), value: null };
  return {
    name: line.slice(0, at).trim(),
    value: line
      .slice(at + 1)
      .trim()
      .replace(/\\n/g, '\n'),
  };
}

/**
 * Chữ dán vào ô tên có phải là cả một bảng không: nhiều dòng `tên: giá trị`, hoặc hai cột chép từ
 * bảng tính.
 */
export function rowsFromPaste(text: string): Field[] | null {
  const lines = text.split(/\r?\n/).filter((line) => line.trim());
  const tabbed = lines.every((line) => line.includes('\t'));
  if (lines.length < 2 && !tabbed) return null;
  if (tabbed && lines.length) {
    return lines.map((line) => {
      const [name = '', value = '', description = ''] = line.split('\t').map((cell) => cell.trim());
      return { name, value, description, enabled: true };
    });
  }
  return lines.every((line) => line.includes(':')) ? fromBulk(lines.join('\n')) : null;
}
