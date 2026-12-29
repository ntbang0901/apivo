import { useEffect } from 'react';
import { create } from 'zustand';
import type { KeystoreSignInView, KeystoreView } from '@/engine/api';
import { call, EngineError, errorMessage } from '@/engine/client';
import { onEngine } from './events';

interface Keystores {
  /** `null` until first read. */
  list: KeystoreView[] | null;
  /** Names of connections created by a newer app version that this one cannot read. */
  unreadable: string[];
  problem: string | null;
  /** The newest step of each connection's sign-in, by ID. */
  signIns: Record<string, KeystoreSignInView>;
}

/** Connections to external stores. No sign-in key or value lives here. */
export const useKeystores = create<Keystores>(() => ({
  list: null,
  unreadable: [],
  problem: null,
  signIns: {},
}));

let run = 0;

export async function readKeystores(): Promise<void> {
  const mine = ++run;
  try {
    const { stores, unreadable } = await call('keystore.list');
    if (mine === run) useKeystores.setState({ list: stores, unreadable, problem: null });
  } catch (error) {
    if (mine === run) useKeystores.setState({ problem: errorMessage(error) });
  }
}

const follow = () => {
  if (useKeystores.getState().list !== null) void readKeystores();
};
onEngine('vaultChanged', follow);
onEngine('resync', follow);
onEngine('keystoreSignIn', ({ view }) => {
  // Once stopped the store no longer shows signing in, while the vault did not change so no other news comes.
  if (view.state === 'cancelled') follow();
  useKeystores.setState(({ signIns }) => ({ signIns: { ...signIns, [view.store]: view } }));
});

export function useKeystoreList(): KeystoreView[] | null {
  const list = useKeystores((stores) => stores.list);
  const isUnread = list === null;
  useEffect(() => {
    if (isUnread) void readKeystores();
  }, [isUnread]);
  return list;
}

/**
 * Something for signing in to do. A store with a typed token or Secret ID only when still missing: other
 * errors are not helped by signing in.
 */
export function needsSignIn({ state, step }: KeystoreView): boolean {
  if (step === 'token' || step === 'secretId') return state.type === 'noCredentials';
  return step !== null && ['signedOut', 'signingIn', 'failed'].includes(state.type);
}

/** The sign-in dialog lives in the vault feature, while every input may need it. */
let prompt: (store: string) => Promise<boolean> = async () => false;

export function setSignInPrompt(next: (store: string) => Promise<boolean>): void {
  prompt = next;
}

/** `false` when the user does not sign in. */
export const askToSignIn = (store: string): Promise<boolean> => prompt(store);

/** The ID of the connection this error requires signing in to, or `null`. */
function wantsSignIn(error: unknown): string | null {
  if (!(error instanceof EngineError) || error.code !== 'keystoreSignIn') return null;
  const detail = error.detail as { store?: unknown } | null;
  return typeof detail?.store === 'string' ? detail.store : null;
}

/**
 * Does work needing an external store. Not signed in, asks and retries once. `undefined` when the user does
 * not sign in.
 */
export async function withKeystore<T>(work: () => Promise<T>): Promise<T | undefined> {
  try {
    return await work();
  } catch (error) {
    const store = wantsSignIn(error);
    if (store === null) throw error;
    return (await askToSignIn(store)) ? await work() : undefined;
  }
}
