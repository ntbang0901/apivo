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

it('thời gian còn lại luôn làm tròn xuống', () => {
  expect(spell(59_999)).toBe('59 giây');
  expect(spell(3_599_999)).toBe('59 phút');
  expect(spell(7_200_000)).toBe('2 giờ');
  expect(spell(400 * 86_400_000)).toBe('400 ngày');
});

it('sắp hết hạn, đã hết hạn và không rõ thời hạn đều nói thành chữ', () => {
  expect(lifeOf(NOW + 60_000, NOW)).toEqual({ text: 'Còn 1 phút', tone: 'warn' });
  expect(lifeOf(NOW, NOW)).toEqual({ text: 'Đã hết hạn', tone: 'error' });
  expect(lifeOf(null, NOW)).toEqual({ text: 'Không rõ thời hạn', tone: 'plain' });
});

it('gọi token bằng tài khoản, rồi tới tên, rồi tới nơi cấp', () => {
  expect(titleOf(token({ account: 'bưởi@example.com', name: 'Sách' }))).toBe('bưởi@example.com');
  expect(titleOf(token({ name: 'Sách' }))).toBe('Sách');
  expect(titleOf(token({}))).toBe('login.example.com');
  expect(titleOf(token({ from: { type: 'unknown' } }))).toBe('Không rõ nguồn');
});

it('request đăng nhập đã bị xóa thì nói rõ', () => {
  expect(sourceOf({ from: { type: 'request', request: 'mất' } })).toBe('Từ một request đã xóa');
  expect(sourceOf(token({}))).toBe('Client Credentials · login.example.com');
  const from = { type: 'aws', host: 'cong-ty.awsapps.com' } as const;
  expect(sourceOf({ from })).toBe('AWS SSO · cong-ty.awsapps.com');
});
