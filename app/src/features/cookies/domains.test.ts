import { describe, expect, it } from 'vitest';
import { cookieOf as cookie } from '../../../tests/cookies';
import { domainFor, domainsOf, fromInputTime, headerOf, toInputTime } from './domains';

describe('kho cookie', () => {
  const jar = [
    cookie('b.test', 'sid'),
    cookie('a.test', 'item10'),
    cookie('a.test', 'item9'),
    cookie('a.test', 'item9', { path: '/admin' }),
  ];

  it('grouped by domain, numbers in names sorted by value', () => {
    const domains = domainsOf(jar);
    expect(domains.map(({ name }) => name)).toEqual(['a.test', 'b.test']);
    expect(domains[0]?.cookies.map(({ name, path }) => name + path)).toEqual([
      'item9/',
      'item9/admin',
      'item10/',
    ]);
  });

  it('searching by domain or cookie name', () => {
    expect(domainsOf(jar, 'B.te').map(({ name }) => name)).toEqual(['b.test']);
    expect(domainsOf(jar, 'ITEM').map(({ name }) => name)).toEqual(['a.test']);
    expect(domainsOf(jar, 'khong co')).toEqual([]);
  });

  it('picks the closest parent domain without mistaking a domain that only shares the ending', () => {
    const domains = domainsOf([cookie('a.test', 'x'), cookie('v2.a.test', 'y')]);
    expect(domainFor('api.v2.a.test', domains)).toBe('v2.a.test');
    expect(domainFor('banana.test', domains)).toBe('banana.test');
  });

  it('copying as a Cookie header leaves out expired cookies', () => {
    const now = 1000;
    const list = [cookie('a', 'x'), cookie('a', 'cu', { expires: 999 }), cookie('a', '', {})];
    expect(headerOf(list, now)).toBe('x=gia-tri-x; gia-tri-');
  });

  it('converting between a timestamp and the date picker', () => {
    const at = new Date(2030, 0, 2, 3, 4).getTime();
    expect(toInputTime(at)).toBe('2030-01-02T03:04');
    expect(fromInputTime(toInputTime(at))).toBe(at);
    expect(fromInputTime('')).toBeNull();
    expect(toInputTime(8.64e15)).toBe('');
  });
});
