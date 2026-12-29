import { describe, expect, it } from 'vitest';
import type { KeystoreView } from '@/engine/api';
import { needsSignIn } from './keystore';

const store = (step: KeystoreView['step'], type: string) =>
  ({ step, state: { type } }) as KeystoreView;

describe('when to offer store sign-in', () => {
  it('a store with sessions offers it with no session or after a failure', () => {
    expect(needsSignIn(store('browser', 'signedOut'))).toBe(true);
    expect(needsSignIn(store('password', 'failed'))).toBe(true);
    expect(needsSignIn(store('browser', 'ready'))).toBe(false);
  });

  it('a store using typed keys offers it only when a key is missing', () => {
    expect(needsSignIn(store('token', 'noCredentials'))).toBe(true);
    expect(needsSignIn(store('secretId', 'failed'))).toBe(false);
  });

  it('without an access key the MFA code does not help', () => {
    expect(needsSignIn(store('code', 'noCredentials'))).toBe(false);
    expect(needsSignIn(store(null, 'noCredentials'))).toBe(false);
  });
});
