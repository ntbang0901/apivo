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

it('a correct script underlines nothing', () => {
  const code = `const x = await pm.sendRequest('a');
tests['cũ'] = responseCode.code === 200;
pm.test(\`mã \${x}\`, () => pm.response.to.have.status(200));
if (!x) return;`;
  expect(problems(code)).toEqual([]);
});

it('points at the unclosed bracket or string', () => {
  expect(problems("pm.test('a', () => {\n  pm.expect(1);\n")).toEqual([
    '( | this “(” is never closed',
    '{ | this “{” is never closed',
  ]);
  expect(problems("const a = 'xin chào;\nb();")).toEqual([
    "'xin chào; | this string is not closed",
  ]);
});

it('other errors point at the first unreadable spot', () => {
  expect(problems('const = 1;\nvar b = ;')).toEqual(['= | this is not valid JavaScript']);
  expect(problems('x = { a: 1 b: 2 };')).toHaveLength(1);
});

it('using the response in a pre-request script is flagged, since there is none yet', () => {
  const code = 'pm.environment.set("id", pm.response.json().id);';
  expect(problems(code, 'beforeRequest')).toEqual([
    'pm.response | the request has not been sent yet, so there is no response',
  ]);
  expect(problems(code)).toEqual([]);
});

it.each(['beforeRequest', 'afterResponse'] as const)(
  'inserted snippets are not underlined: %s',
  (phase) => {
    const snippets = snippetsFor(phase).flatMap((group) => group.snippets);
    expect(snippets.flatMap(({ code }) => problems(code, phase))).toEqual([]);
  },
);
