import { useEffect } from 'react';
import { create } from 'zustand';
import type { KeystoreSignInView, KeystoreView } from '@/engine/api';
import { call, EngineError, errorMessage } from '@/engine/client';
import { onEngine } from './events';

interface Keystores {
  /** `null` khi chưa đọc lần nào. */
  list: KeystoreView[] | null;
  /** Tên những kết nối do bản app mới hơn tạo ra, bản này không đọc được. */
  unreadable: string[];
  problem: string | null;
  /** Bước mới nhất của lần đăng nhập mỗi kết nối, theo ID. */
  signIns: Record<string, KeystoreSignInView>;
}

/** Các kết nối tới kho ngoài. Không khóa đăng nhập hay giá trị nào nằm ở đây. */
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
  // Bị dừng thì kho thôi hiện là đang đăng nhập, mà két không đổi gì nên không có tin nào khác.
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
 * Có việc cho người đăng nhập làm. Kho dùng token hay Secret ID gõ sẵn thì chỉ khi còn thiếu: lỗi khác
 * thì đăng nhập không giúp gì.
 */
export function needsSignIn({ state, step }: KeystoreView): boolean {
  if (step === 'token' || step === 'secretId') return state.type === 'noCredentials';
  return step !== null && ['signedOut', 'signingIn', 'failed'].includes(state.type);
}

/** Hộp đăng nhập nằm ở tính năng két, còn nơi cần tới nó là cả ô nhập. */
let prompt: (store: string) => Promise<boolean> = async () => false;

export function setSignInPrompt(next: (store: string) => Promise<boolean>): void {
  prompt = next;
}

/** `false` khi người dùng không đăng nhập. */
export const askToSignIn = (store: string): Promise<boolean> => prompt(store);

/** ID của kết nối mà lỗi này đòi đăng nhập, hoặc `null`. */
function wantsSignIn(error: unknown): string | null {
  if (!(error instanceof EngineError) || error.code !== 'keystoreSignIn') return null;
  const detail = error.detail as { store?: unknown } | null;
  return typeof detail?.store === 'string' ? detail.store : null;
}

/**
 * Làm một việc cần kho ngoài. Chưa đăng nhập thì hỏi rồi làm lại một lần. `undefined` khi người dùng
 * không đăng nhập.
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
