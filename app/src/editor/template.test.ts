import { describe, expect, it } from 'vitest';
import type { VisibleVariable } from '@/engine/api';
import { TRIAL } from '@/state/trials';
import { endOfPlace, nameToEdit, splitTemplate, typingName, variableState } from './template';

const variable = (name: string, extra: Partial<VisibleVariable> = {}): VisibleVariable => ({
  name,
  value: 'x',
  secret: false,
  origin: 'environment',
  scope: 'e1',
  scopeName: 'Dev',
  shadowed: false,
  empty: false,
  fromVault: null,
  ...extra,
});

describe('splitTemplate', () => {
  it('splits plain text and variables and joins back exactly', () => {
    const text = 'https://{{host}}/u/{{id}}?x={{ y }}';
    const pieces = splitTemplate(text);
    expect(pieces.map(({ text }) => text).join('')).toBe(text);
    expect(pieces.flatMap(({ name }) => name ?? [])).toEqual(['host', 'id', ' y ']);
    for (const { text: part, from } of pieces) expect(text.slice(from).startsWith(part)).toBe(true);
  });

  it('does not treat an unclosed brace as a variable', () => {
    expect(splitTemplate('a{{b')).toEqual([{ text: 'a{{b', from: 0 }]);
    expect(splitTemplate('')).toEqual([]);
  });
});

describe('variableState', () => {
  it('tells apart set, secret, dynamic and unset variables', () => {
    const list = [variable('host'), variable('token', { secret: true, value: null })];
    expect(variableState('host', list)).toBe('known');
    expect(variableState('token', list)).toBe('secret');
    expect(variableState('$guid', list)).toBe('dynamic');
    expect(variableState('nope', list)).toBe('unknown');
  });

  it('recognizes empty variables, trial values and variables inside a function', () => {
    const list = [
      variable('host'),
      variable('trống', { value: '', empty: true }),
      variable('thử', { scope: TRIAL }),
    ];
    expect(variableState('trống', list)).toBe('empty');
    expect(variableState('thử', list)).toBe('trial');
    expect(variableState('host | base64', list)).toBe('known');
    expect(variableState('host | hmacSha256(khóa)', list)).toBe('unknown');
    expect(variableState('?Mã OTP', list)).toBe('dynamic');
    expect(nameToEdit('host | hmacSha256(khóa)', list)).toBe('khóa');
    expect(nameToEdit('?Mã OTP', list)).toBeNull();
    expect(nameToEdit('$guid', list)).toBeNull();
  });

  it('recognizes vault items despite extra spaces or decomposed accents', () => {
    const list = [variable('vault:khóa', { secret: true, value: null })];
    expect(variableState('vault: khóa', list)).toBe('secret');
    expect(variableState('vault:khóa'.normalize('NFD'), list)).toBe('secret');
    expect(variableState('vault:khác', list)).toBe('unknown');
  });

  it('uses the variable from the preferred place', () => {
    const list = [variable('a'), variable('a', { secret: true, shadowed: true })];
    expect(variableState('a', list)).toBe('known');
  });
});

describe('typingName', () => {
  it('takes the part of the name typed after {{', () => {
    expect(typingName('a{{ho', 5)).toEqual({ from: 1, name: 'ho' });
    expect(typingName('a{{', 3)).toEqual({ from: 1, name: '' });
    expect(typingName('{{ho}}', 4)).toEqual({ from: 0, name: 'ho' });
  });

  it('does not suggest when the cursor is not where a variable goes', () => {
    expect(typingName('{{a}} b', 7)).toBeNull();
    expect(typingName('a{', 2)).toBeNull();
    expect(typingName('{{a', 1)).toBeNull();
  });
});

describe('endOfPlace', () => {
  it('replaces the rest of the variable being edited too', () => {
    expect(endOfPlace('{{host}}/x', 4)).toEqual({ to: 8, isPiped: false });
    expect(endOfPlace('{{mã khách}}/x', 3)).toEqual({ to: 12, isPiped: false });
    expect(endOfPlace('{{ho /x', 4)).toEqual({ to: 4, isPiped: false });
  });

  it('does not run into a following function or JSON braces', () => {
    expect(endOfPlace('{{host | hex}}', 4)).toEqual({ to: 6, isPiped: true });
    expect(endOfPlace('{"a":{"b":"{{ho"}}', 15)).toEqual({ to: 15, isPiped: false });
    expect(endOfPlace('{{ho | x và {{b}}', 4)).toEqual({ to: 4, isPiped: false });
  });
});
