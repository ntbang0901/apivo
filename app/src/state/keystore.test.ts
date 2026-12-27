import { describe, expect, it } from 'vitest';
import type { KeystoreView } from '@/engine/api';
import { needsSignIn } from './keystore';

const store = (step: KeystoreView['step'], type: string) =>
  ({ step, state: { type } }) as KeystoreView;

describe('lúc nào mời đăng nhập kho', () => {
  it('kho có phiên thì mời khi chưa có phiên hoặc lần trước hỏng', () => {
    expect(needsSignIn(store('browser', 'signedOut'))).toBe(true);
    expect(needsSignIn(store('password', 'failed'))).toBe(true);
    expect(needsSignIn(store('browser', 'ready'))).toBe(false);
  });

  it('kho dùng khóa gõ sẵn chỉ mời khi còn thiếu khóa', () => {
    expect(needsSignIn(store('token', 'noCredentials'))).toBe(true);
    expect(needsSignIn(store('secretId', 'failed'))).toBe(false);
  });

  it('thiếu access key thì mã MFA không giúp gì', () => {
    expect(needsSignIn(store('code', 'noCredentials'))).toBe(false);
    expect(needsSignIn(store(null, 'noCredentials'))).toBe(false);
  });
});
