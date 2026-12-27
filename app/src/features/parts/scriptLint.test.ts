import { javascript } from '@codemirror/lang-javascript';
import { EditorState } from '@codemirror/state';
import { expect, it } from 'vitest';
import type { ScriptPhase } from '@/engine/api';
import { problemsIn } from './scriptLint';
import { snippetsFor } from './snippets';

const problems = (code: string, phase: ScriptPhase = 'afterResponse') =>
  problemsIn(EditorState.create({ doc: code, extensions: javascript() }), phase).map(
    ({ from, to, message }) => `${code.slice(from, to)} | ${message}`,
  );

it('script viết đúng thì không gạch gì', () => {
  const code = `const x = await pm.sendRequest('a');
tests['cũ'] = responseCode.code === 200;
pm.test(\`mã \${x}\`, () => pm.response.to.have.status(200));
if (!x) return;`;
  expect(problems(code)).toEqual([]);
});

it('chỉ đúng dấu ngoặc chưa đóng và chuỗi chưa đóng', () => {
  expect(problems("pm.test('a', () => {\n  pm.expect(1);\n")).toEqual([
    '( | dấu “(” này chưa được đóng',
    '{ | dấu “{” này chưa được đóng',
  ]);
  expect(problems("const a = 'xin chào;\nb();")).toEqual(["'xin chào; | chuỗi này chưa đóng"]);
});

it('lỗi khác thì chỉ chỗ đầu tiên đọc không ra', () => {
  expect(problems('const = 1;\nvar b = ;')).toEqual(['= | chỗ này chưa đúng cú pháp JavaScript']);
  expect(problems('x = { a: 1 b: 2 };')).toHaveLength(1);
});

it('dùng response trong script trước khi gửi thì nhắc, vì lúc đó chưa có', () => {
  const code = 'pm.environment.set("id", pm.response.json().id);';
  expect(problems(code, 'beforeRequest')).toEqual([
    'pm.response | lúc này request chưa được gửi nên chưa có response',
  ]);
  expect(problems(code)).toEqual([]);
});

it.each(['beforeRequest', 'afterResponse'] as const)('mẫu chèn sẵn không bị gạch: %s', (phase) => {
  const snippets = snippetsFor(phase).flatMap((group) => group.snippets);
  expect(snippets.flatMap(({ code }) => problems(code, phase))).toEqual([]);
});
