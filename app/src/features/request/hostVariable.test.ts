import { describe, expect, it } from 'vitest';
import type { VisibleVariable } from '@/engine/api';
import { hostVariable, swapped, swappedBack } from './hostVariable';

const variable = (name: string, value: string | null, more: Partial<VisibleVariable> = {}) =>
  ({
    name,
    value,
    secret: false,
    fromVault: null,
    shadowed: false,
    ...more,
  }) as VisibleVariable;

const variables = [
  variable('root', 'https://a.example'),
  variable('api', 'https://a.example/v1'),
  variable('plain', 'a.example'),
  variable('hidden', 'https://secret.test', { secret: true }),
  variable('old', 'https://old.test', { shadowed: true }),
];
const named = (url: string) => hostVariable(url, variables)?.name ?? null;

describe('replacing the host with a variable', () => {
  it('takes the longest value matching a whole segment', () => {
    expect(named('https://a.example/v1/books?x=1')).toBe('api');
    expect(named('https://a.example/v10')).toBe('root');
    expect(named('https://a.example')).toBe('root');
    expect(named('https://a.example?q=1')).toBe('root');
  });

  it.each([
    'https://a.example.com/x',
    'a.example/x',
    'https://secret.test/x',
    'https://old.test/x',
    '{{root}}/x',
  ])('does not suggest for %s', (url) => {
    expect(named(url)).toBeNull();
  });

  it('undo only restores the host part', () => {
    const found = { name: 'root', value: 'https://a.example' };
    const after = swapped('https://a.example/x', found);
    expect(after).toBe('{{root}}/x');
    expect(swappedBack(`${after}?a=1`, found)).toBe('https://a.example/x?a=1');
    expect(swappedBack('{{khác}}/x', found)).toBeNull();
  });
});
