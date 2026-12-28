import { useCallback, useEffect, useRef, useState } from 'react';
import type { JsonValue, ViewInfo, ViewOf } from '@/engine/api';
import { call, EngineError, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { beautify } from './beautify';
import { BodyText } from './bodyText';
import { ExpressionError, parseMarkup, runXPath } from './filter/xpath';
import { isBeautified, isText } from './kinds';

/** Đọc cả tài liệu thành cây trên luồng của giao diện, nên không nhận tài liệu quá lớn. */
export const MOST_MARKUP = 10 * 1024 * 1024;

export interface Wanted {
  view: ViewOf;
  xpath: string | null;
}

export interface Body {
  /** Cách nhìn đã cho ra body này. */
  wanted: Wanted;
  info: ViewInfo;
  text: BodyText;
  /** Số kết quả lọc. */
  results: number | null;
  /** `text` là chữ của `wanted.view`, nên hỏi được phần ruột về từng chỗ trong đó. */
  isFromView: boolean;
  /** Đã xin bản đẹp mà không làm được. */
  isPlain: boolean;
}

export interface BodyProblem {
  message: string;
  /** Chỗ sai trong biểu thức lọc. */
  at: number | null;
}

const KEPT = 8;
const KEPT_LENGTH = 150 * 1024 * 1024;
const cache = new Map<string, Body>();

function remember(key: string, body: Body): void {
  cache.delete(key);
  cache.set(key, body);
  const total = () => [...cache.values()].reduce((sum, { text }) => sum + text.length, 0);
  while (cache.size > 1 && (cache.size > KEPT || total() > KEPT_LENGTH)) {
    cache.delete(cache.keys().next().value ?? '');
  }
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

/** Đọc trước, để khung body mở ra là có chữ ngay. */
export async function readAhead(wanted: Wanted): Promise<Body> {
  const key = JSON.stringify(wanted);
  const body = cache.get(key) ?? (await loadBody(wanted));
  remember(key, body);
  return body;
}

interface Reading {
  body: Body | null;
  problem: BodyProblem | null;
  isLoading: boolean;
}

/**
 * Body theo cách nhìn mong muốn. Trong lúc chờ, hoặc khi biểu thức lọc sai, body cũ vẫn ở đó; chưa có
 * body cũ thì hiện bản không lọc.
 */
export function useBody(wanted: Wanted): Reading & { retry: () => void } {
  const key = JSON.stringify(wanted);
  const [state, setState] = useState<Reading & { key: string }>(() => {
    const body = cache.get(key) ?? null;
    return { key: body ? key : '', body, problem: null, isLoading: !body };
  });
  const [attempt, setAttempt] = useState(0);
  const tried = useRef(attempt);
  const latest = useRef(state);
  latest.current = state;
  useEffect(() => {
    if (latest.current.key === key && tried.current === attempt) {
      // Vừa đổi sang cách nhìn khác rồi quay về trước khi cách kia đọc xong.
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
  if (error instanceof ExpressionError) return { message: error.message, at: error.at };
  const detail = error instanceof EngineError ? error.detail : null;
  const at = (detail as { at?: JsonValue } | null)?.at;
  return { message: errorMessage(error), at: typeof at === 'number' ? at : null };
}
