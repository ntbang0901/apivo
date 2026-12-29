import { useCallback, useEffect, useRef, useState } from 'react';
import type { JsonValue, ViewInfo, ViewOf } from '@/engine/api';
import { call, EngineError, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { beautify } from './beautify';
import { cachedBody, rememberBody } from './bodyCache';
import { BodyText } from './bodyText';
import { ExpressionError, parseMarkup, runXPath } from './filter/xpath';
import { isBeautified, isText } from './kinds';

/** Reading a whole document into a tree on the interface thread, so it does not take very large ones. */
export const MOST_MARKUP = 10 * 1024 * 1024;

export interface Wanted {
  view: ViewOf;
  xpath: string | null;
}

export interface Body {
  /** The view that produced this body. */
  wanted: Wanted;
  info: ViewInfo;
  text: BodyText;
  /** The number of filter results. */
  results: number | null;
  /** `text` is the text of `wanted.view`, so the engine can be asked about places in it. */
  isFromView: boolean;
  /** A formatted version was asked for and could not be made. */
  isPlain: boolean;
}

export interface BodyProblem {
  message: string;
  /** The error in the filter expression. */
  at: number | null;
  /** The engine dropped this response to make room for a newer one, so asking again is pointless. */
  isGone?: boolean;
}

export async function loadBody(wanted: Wanted): Promise<Body> {
  const key = JSON.stringify(wanted);
  const { view, xpath } = wanted;
  const info = await call('response.view', { view });
  const text = BodyText.ofView(key, view, info);
  const plain = { wanted, info, text, results: info.results, isFromView: true, isPlain: false };
  if (!isText(info.kind) || !info.parts) return plain;
  if (xpath !== null) {
    if (info.length > MOST_MARKUP) {
      throw new ExpressionError(t('This body is too large to filter with XPath'));
    }
    const document = parseMarkup(await text.whole(), info.kind === 'html');
    const found = runXPath(document, xpath);
    return {
      ...plain,
      text: BodyText.of(key, found.text),
      results: found.count,
      isFromView: false,
    };
  }
  if (view.indent !== undefined && isBeautified(info.kind)) {
    const made = await beautify({ kind: info.kind, text: await text.whole(), indent: view.indent });
    if (made === null) return { ...plain, isPlain: true };
    return { ...plain, text: BodyText.of(key, made), isFromView: false };
  }
  await text.part(0);
  return { ...plain, isPlain: view.indent !== undefined && info.problem !== null };
}

/** Reads ahead, so the body pane has text as soon as it opens. */
export async function readAhead(wanted: Wanted): Promise<Body> {
  const key = JSON.stringify(wanted);
  const body = cachedBody(key) ?? (await loadBody(wanted));
  rememberBody(key, body);
  return body;
}

interface Reading {
  body: Body | null;
  problem: BodyProblem | null;
  isLoading: boolean;
}

/**
 * The body in the wanted view. While waiting, or with a wrong filter, the old body stays; with no old body
 * the unfiltered one shows.
 */
export function useBody(wanted: Wanted): Reading & { retry: () => void } {
  const key = JSON.stringify(wanted);
  const [state, setState] = useState<Reading & { key: string }>(() => {
    const body = cachedBody(key) ?? null;
    return { key: body ? key : '', body, problem: null, isLoading: !body };
  });
  const [attempt, setAttempt] = useState(0);
  const tried = useRef(attempt);
  const latest = useRef(state);
  latest.current = state;
  useEffect(() => {
    if (latest.current.key === key && tried.current === attempt) {
      // Switched views and back before the other finished loading.
      setState((old) => (old.isLoading ? { ...old, isLoading: false } : old));
      return;
    }
    tried.current = attempt;
    let stale = false;
    const settle = (body: Body | null, problem: BodyProblem | null) =>
      !stale && setState({ key, body, problem, isLoading: false });
    const run = async () => {
      const wanted: Wanted = JSON.parse(key);
      const { view, xpath } = wanted;
      try {
        settle(await readAhead(wanted), null);
      } catch (error) {
        const old = latest.current.body;
        const { filter: _, ...unfiltered } = view;
        const isSame = old?.wanted.view.id === view.id;
        const isFiltered = xpath !== null || view.filter !== undefined;
        const loadUnfiltered = () => loadBody({ view: unfiltered, xpath: null }).catch(() => null);
        const fallback = isSame ? old : isFiltered ? await loadUnfiltered() : null;
        settle(fallback, problemOf(error));
      }
    };
    const timer = setTimeout(() => !stale && setState((old) => ({ ...old, isLoading: true })), 150);
    void run().finally(() => clearTimeout(timer));
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [key, attempt]);
  const retry = useCallback(() => setAttempt((old) => old + 1), []);
  return { ...state, retry };
}

function problemOf(error: unknown): BodyProblem {
  if (error instanceof ExpressionError) {
    return { message: error.message, at: error.at };
  }
  const detail = error instanceof EngineError ? error.detail : null;
  const at = (detail as { at?: JsonValue } | null)?.at;
  return {
    message: errorMessage(error),
    at: typeof at === 'number' ? at : null,
    isGone: error instanceof EngineError && error.code === 'notFound',
  };
}
