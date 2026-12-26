import { javascript } from '@codemirror/lang-javascript';
import { EditorState } from '@codemirror/state';
import { expect, it } from 'vitest';
import { literalAround, readInstead, readsVariable } from './scriptValue';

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

/** Script sau khi đổi phần đang chọn thành lời gọi đọc `name`. */
const swapped = (marked: string, name: string) => {
  const [before = '', chosen = '', after = ''] = marked.split('|');
  const state = EditorState.create({ doc: before + chosen + after, extensions: javascript() });
  const change = readInstead(state, before.length, before.length + chosen.length, name);
  return change && state.update({ changes: change }).state.doc.toString();
};

it('mục trong két được đọc bằng await, ở ngoài mọi hàm hay trong hàm async', () => {
  expect(swapped("const a = '|abc|';", 'vault:khóa')).toBe('const a = await pm.vault.get("khóa");');
  expect(swapped("run(async () => send('|abc|'));", 'vault:k')).toBe(
    'run(async () => send(await pm.vault.get("k")));',
  );
  expect(swapped("({ async b() { return '|abc|'; } });", 'vault:k')).toBe(
    '({ async b() { return await pm.vault.get("k"); } });',
  );
  expect(swapped("'|a.b|'.split('.');", 'vault:k')).toBe('(await pm.vault.get("k")).split(\'.\');');
});

it('trong hàm không đợi được thì để nguyên, còn biến thường thì chỗ nào cũng đọc được', () => {
  for (const code of [
    "pm.test('x', () => { send('|abc|'); });",
    "function a() { return '|abc|'; }",
    "({ b() { return '|abc|'; } });",
    "list.map(async => '|abc|');",
  ]) {
    expect(swapped(code, 'vault:k'), code).toBeNull();
    expect(swapped(code, 'k'), code).toBe(code.replace("'|abc|'", 'pm.variables.get("k")'));
  }
});
