import { beforeEach, expect, it } from 'vitest';
import type { TokenView } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { lifeOf, sourceOf, spell, titleOf } from './words';

const NOW = 1_800_000_000_000;
const token = (more: Partial<TokenView>): TokenView => ({
  id: 'a',
  active: true,
  name: '',
  from: { type: 'provider', grant: 'client_credentials', host: 'login.example.com' },
  account: null,
  scope: null,
  obtainedAt: NOW,
  expiresAt: null,
  canRefresh: false,
  hasIdToken: false,
  hasRefreshToken: false,
  ...more,
});

beforeEach(() => {
  fakeEngine();
  fillWorld();
});

it('the remaining time always rounds down', () => {
  expect(spell(59_999)).toBe('59 seconds');
  expect(spell(3_599_999)).toBe('59 minutes');
  expect(spell(7_200_000)).toBe('2 hours');
  expect(spell(400 * 86_400_000)).toBe('400 days');
});

it('about to expire, expired and unknown expiry are all said in words', () => {
  expect(lifeOf(NOW + 60_000, NOW)).toEqual({ text: '1 minute left', tone: 'warn' });
  expect(lifeOf(NOW, NOW)).toEqual({ text: 'Expired', tone: 'error' });
  expect(lifeOf(null, NOW)).toEqual({ text: 'Unknown expiry', tone: 'plain' });
});

it('calls a token by account, then by name, then by issuer', () => {
  expect(titleOf(token({ account: 'bưởi@example.com', name: 'Sách' }))).toBe('bưởi@example.com');
  expect(titleOf(token({ name: 'Sách' }))).toBe('Sách');
  expect(titleOf(token({}))).toBe('login.example.com');
  expect(titleOf(token({ from: { type: 'unknown' } }))).toBe('Unknown source');
});

it('says so when the sign-in request was deleted', () => {
  expect(sourceOf({ from: { type: 'request', request: 'mất' } })).toBe('From a deleted request');
  expect(sourceOf(token({}))).toBe('Client Credentials · login.example.com');
  const from = { type: 'aws', host: 'cong-ty.awsapps.com' } as const;
  expect(sourceOf({ from })).toBe('AWS SSO · cong-ty.awsapps.com');
});
