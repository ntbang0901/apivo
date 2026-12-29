import { CompletionContext } from '@codemirror/autocomplete';
import { javascript } from '@codemirror/lang-javascript';
import { EditorState } from '@codemirror/state';
import { describe, expect, it } from 'vitest';
import { scriptCompletion } from '../scriptApi';
import { callAt, known, type OuterScript, outerScripts } from './functions';

const stateOf = (code: string, outer: OuterScript[] = []) =>
  EditorState.create({ doc: code, extensions: [javascript(), outerScripts.of(outer)] });

const names = (code: string, outer: OuterScript[] = []) =>
  known(stateOf(code, outer)).map(({ name, params }) => `${name}(${params.join(', ')})`);

describe('reading functions in scripts', () => {
  it('sees function declarations, arrow functions and functions in objects', () => {
    expect(
      names(`function add(a, b = 1, ...rest) {}
const f = async x => x;
const utils = { join(a, { b }) {}, d: (e) => 1, g: function (h) {}, n: 2, sâu: { hơn() {} } };
globalThis.k = function (m) {};
utils.sau = () => 0;`),
    ).toEqual([
      'add(a, b = 1, ...rest)',
      'f(x)',
      'utils.join(a, { b })',
      'utils.d(e)',
      'utils.g(h)',
      'utils.sâu.hơn()',
      'k(m)',
      'utils.sau()',
    ]);
  });

  it('folder and collection scripts only expose functions that become globals', () => {
    const code = `function rieng() {}
const cung = () => {};
const kho = { dem() {} };
kho.them = () => {};
tong = (a) => a;
tien = { doi(x) {} };
globalThis.chung = function () {};`;
    expect(names('', [{ from: 'Kho', code }])).toEqual(['tong(a)', 'tien.doi(x)', 'chung()']);
  });

  it("a function in the script being edited hides a parent's of the same name", () => {
    const found = known(
      stateOf('function tong(b) {}', [{ from: 'Kho', code: 'tong = (a) => a;' }]),
    );
    expect(found.map(({ params, from }) => [params, from])).toEqual([[['b'], null]]);
  });

  it('reads description, parameters, return value and examples from the comment right before', () => {
    const [sum, bare] = known(
      stateOf(
        '/**\n * Cộng hai số 🧮.\n * Dùng cho giỏ hàng.\n *\n * @param {number} a - số thứ nhất\n * @param {Array<{id: string}>} [b=[]] số thứ hai,\n *   viết dài became hai dòng\n * @returns {number} tổng\n * @deprecated dùng total\n * @example\n * sum(1, 2);\n *   // 3\n */\nfunction sum(a, b) {}\n/* không phải tài liệu */\nfunction bare() {}',
      ),
    );
    expect(sum?.doc).toEqual({
      about: 'Cộng hai số 🧮.\nDùng cho giỏ hàng.',
      params: [
        { name: 'a', type: 'number', about: 'số thứ nhất' },
        { name: 'b', type: 'Array<{id: string}>', about: 'số thứ hai, viết dài became hai dòng' },
      ],
      returns: { type: 'number', about: 'tổng' },
      deprecated: 'dùng total',
      examples: ['sum(1, 2);\n  // 3'],
    });
    expect(bare?.doc).toBeNull();
  });

  it('while typing arguments it knows which function and which parameter', () => {
    const at = (code: string) => {
      const state = stateOf(code.replace('|', ''));
      const found = callAt(state, code.indexOf('|'));
      return found && [found.name, found.index];
    };
    expect(at('add(|)')).toEqual(['add', 0]);
    expect(at('add(1, |')).toEqual(['add', 1]);
    expect(at('add(1, utils.join([1, 2], {a, b}, |))')).toEqual(['utils.join', 2]);
    expect(at('add(1, utils.join()|)')).toEqual(['add', 1]);
    expect(at('globalThis.k(|)')).toEqual(['k', 0]);
    expect(at('add|(1)')).toBeNull();
    expect(at('add(1)|')).toBeNull();
  });
});

describe('suggestions while typing', () => {
  const options = async (code: string, outer: OuterScript[]) => {
    const state = stateOf(code, outer);
    const found = await scriptCompletion(new CompletionContext(state, code.length, true));
    return (found?.options ?? []).map(({ label, detail }) => `${label}${detail ?? ''}`);
  };
  const outer = [{ from: 'Kho', code: '/** Cộng. */\ntong = (a, b) => a;\ntien = { doi(x) {} };' }];

  it('includes parent functions with their parameters, each name once', async () => {
    const all = await options('function gap() {}\ngap(); t', outer);
    expect(all).toContain('tong(a, b)');
    expect(all).toContain('tien');
    expect(all.filter((one) => one.startsWith('gap'))).toEqual(['gap()']);
  });

  it("after a dot it suggests the object's functions", async () => {
    expect(await options('tien.', outer)).toEqual(['doi(x)']);
  });

  it('suggests `pm.*` according to where you are typing', async () => {
    expect(await options('pm.environment.', [])).toContain('set(name, value)');
    expect(await options('pm.expect(1).to.', [])).toContain('eql(value)');
  });
});
