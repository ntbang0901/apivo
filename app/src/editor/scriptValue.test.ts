import { expect, it } from 'vitest';
import { literalAround, readsVariable } from './scriptValue';

/** Dấu `|` là hai đầu vùng chọn. */
const around = (marked: string) => {
  const [before = '', chosen = '', after = ''] = marked.split('|');
  const code = before + chosen + after;
  const found = literalAround(code, before.length, before.length + chosen.length);
  return found && code.slice(found.from, found.to);
};

it('lấy cả dấu nháy quanh chữ đang chọn, hoặc đúng con số đang chọn', () => {
  expect(around("const a = '|abc|';")).toBe("'abc'");
  expect(around('send(|"có dấu cách"|)')).toBe('"có dấu cách"');
  expect(around('x > |1250|;')).toBe('1250');
});

it('không đụng vào một phần của chuỗi, của tên hay chuỗi có biểu thức', () => {
  // biome-ignore lint/suspicious/noTemplateCurlyInString: đây là script cần đọc, không phải mẫu
  for (const code of ["'ab|c|'", 'x|12|', '1|.5|', '`|a${b}|`', '|abc|', 'a.|b|']) {
    expect(around(code), code).toBeNull();
  }
});

it('tên có dấu nháy vẫn ra script chạy được', () => {
  expect(readsVariable('mã "đơn"')).toBe('pm.variables.get("mã \\"đơn\\"")');
});
