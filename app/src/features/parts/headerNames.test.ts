import { describe, expect, it } from 'vitest';
import { HEADER_NAMES, meantHeader } from './headerNames';

describe('guessing a mistyped header name', () => {
  it.each([
    ['Conten-Type', 'Content-Type'],
    ['Contennt-Type', 'Content-Type'],
    ['contetn-type', 'Content-Type'],
    ['Athorization', 'Authorization'],
    ['Referrer', 'Referer'],
    ['User-Agemt', 'User-Agent'],
  ])('%s is %s', (typed, meant) => expect(meantHeader(typed)).toBe(meant));

  it.each([
    ...HEADER_NAMES,
    // Half typed names, short names, and real names close to a familiar one.
    'Content-Typ',
    'Dat',
    'Hosts',
    'X-Forwarded-Port',
    'X-Real-IP',
    'X-Client',
    '{{Conten}}-Type',
    '',
  ])('%j is left alone', (name) => expect(meantHeader(name)).toBeNull());
});
