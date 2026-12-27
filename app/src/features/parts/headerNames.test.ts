import { describe, expect, it } from 'vitest';
import { HEADER_NAMES, meantHeader } from './headerNames';

describe('đoán tên header bị gõ nhầm', () => {
  it.each([
    ['Conten-Type', 'Content-Type'],
    ['Contennt-Type', 'Content-Type'],
    ['contetn-type', 'Content-Type'],
    ['Athorization', 'Authorization'],
    ['Referrer', 'Referer'],
    ['User-Agemt', 'User-Agent'],
  ])('%s là %s', (typed, meant) => expect(meantHeader(typed)).toBe(meant));

  it.each([
    ...HEADER_NAMES,
    // Gõ dở, tên ngắn, và những tên thật nằm sát một tên quen thuộc.
    'Content-Typ',
    'Dat',
    'Hosts',
    'X-Forwarded-Port',
    'X-Real-IP',
    'X-Client',
    '{{Conten}}-Type',
    '',
  ])('%j thì để yên', (name) => expect(meantHeader(name)).toBeNull());
});
