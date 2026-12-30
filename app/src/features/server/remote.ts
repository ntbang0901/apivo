import { useCallback, useEffect, useRef, useState } from 'react';
import type { ServerView } from '@/engine/api';
import { call, EngineError, errorMessage } from '@/engine/client';
import { onEngine } from '@/state/events';

/** Why a call to the server failed, as far as the screen has to tell them apart. */
export function remoteKind(error: unknown): string | null {
  if (!(error instanceof EngineError)) return null;
  const detail = error.detail;
  if (!detail || typeof detail !== 'object' || Array.isArray(detail)) return null;
  return typeof detail.remote === 'string' ? detail.remote : null;
}

export interface Loaded<T> {
  /** The last answer, kept while asking again. `undefined` until the first one. */
  data: T | undefined;
  problem: { kind: string | null; message: string } | null;
  loading: boolean;
  reload: () => void;
}

/** `key` names what is asked: a new key asks again and forgets the earlier answer. */
export function useRemote<T>(key: string, load: () => Promise<T>): Loaded<T> {
  const [state, setState] = useState<{
    key: string;
    data?: T;
    problem: Loaded<T>['problem'];
    loading: boolean;
  }>({ key, problem: null, loading: true });
  const latest = useRef(load);
  latest.current = load;
  const turn = useRef(0);
  const reload = useCallback(() => {
    const mine = ++turn.current;
    setState((old) =>
      old.key === key ? { ...old, loading: true } : { key, problem: null, loading: true },
    );
    latest.current().then(
      (data) => {
        if (mine === turn.current) setState({ key, data, problem: null, loading: false });
      },
      (error) => {
        if (mine !== turn.current) return;
        const problem = { kind: remoteKind(error), message: errorMessage(error) };
        setState((old) => ({ ...old, key, problem, loading: false }));
      },
    );
  }, [key]);
  useEffect(() => {
    reload();
    return () => {
      turn.current++;
    };
  }, [reload]);
  const stale = state.key !== key;
  return {
    data: stale ? undefined : state.data,
    problem: stale ? null : state.problem,
    loading: stale || state.loading,
    reload,
  };
}

/** The servers this machine knows, read again when one changes. */
export function useServers(): ServerView[] | undefined {
  const { data, reload } = useRemote('servers', () => call('remote.list'));
  useEffect(() => onEngine('remotesChanged', reload), [reload]);
  return data;
}
