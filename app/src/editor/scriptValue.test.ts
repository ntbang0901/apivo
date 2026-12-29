import { javascript } from '@codemirror/lang-javascript';
import { EditorState } from '@codemirror/state';
import { expect, it } from 'vitest';
import { literalAround, readInstead, readsVariable } from './scriptValue';

/** `|` marks the two ends of the selection. */
const around = (marked: string) => {
  const [before = '', chosen = '', after = ''] = marked.split('|');
  const code = before + chosen + after;
  const found = literalAround(code, before.length, before.length + chosen.length);
  return found && code.slice(found.from, found.to);
};

it('takes the quotes around the selected text too, or exactly the selected number', () => {
  expect(around("const a = '|abc|';")).toBe("'abc'");
  expect(around('send(|"có dấu cách"|)')).toBe('"có dấu cách"');
  expect(around('x > |1250|;')).toBe('1250');
});

it('does not touch part of a string, part of a name or a template with expressions', () => {
  // biome-ignore lint/suspicious/noTemplateCurlyInString: this is a script to read, not a template
  for (const code of ["'ab|c|'", 'x|12|', '1|.5|', '`|a${b}|`', '|abc|', 'a.|b|']) {
    expect(around(code), code).toBeNull();
  }
});

it('a name with quotes still produces a script that runs', () => {
  expect(readsVariable('mã "đơn"')).toBe('pm.variables.get("mã \\"đơn\\"")');
});

/** The script after the selection is turned into a call reading `name`. */
const swapped = (marked: string, name: string) => {
  const [before = '', chosen = '', after = ''] = marked.split('|');
  const state = EditorState.create({ doc: before + chosen + after, extensions: javascript() });
  const change = readInstead(state, before.length, before.length + chosen.length, name);
  return change && state.update({ changes: change }).state.doc.toString();
};

it('a vault item is read with await, outside any function or in an async one', () => {
  expect(swapped("const a = '|abc|';", 'vault:khóa')).toBe('const a = await pm.vault.get("khóa");');
  expect(swapped("run(async () => send('|abc|'));", 'vault:k')).toBe(
    'run(async () => send(await pm.vault.get("k")));',
  );
  expect(swapped("({ async b() { return '|abc|'; } });", 'vault:k')).toBe(
    '({ async b() { return await pm.vault.get("k"); } });',
  );
  expect(swapped("'|a.b|'.split('.');", 'vault:k')).toBe('(await pm.vault.get("k")).split(\'.\');');
});

it('in a function that cannot await it is left alone, while ordinary variables read anywhere', () => {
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
