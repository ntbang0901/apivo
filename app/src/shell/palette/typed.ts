import { createElement, useEffect, useMemo, useState } from 'react';
import { t } from '@/i18n';
import { prepare } from '@/search/match';
import { contributions, type TypedRow } from '../registry';
import type { Entry } from './entries';

type Found = { id: string; row: TypedRow };

const toEntry = ({ id, row }: Found): Entry & { first: boolean } => ({
  key: `typed ${id}`,
  kind: 'typed',
  title: row.title,
  detail: row.detail ?? '',
  picture: () => createElement(row.icon, { size: 14, 'aria-hidden': true }),
  action: row.action,
  text: prepare(row.title),
  first: row.first,
  ...(row.run ? { run: row.run } : {}),
});

const NOTHING: { text: string; found: Found[] } = { text: '', found: [] };

/** Rows built from the text being typed. Some wait for the engine to read them. */
export function useTyped(text: string): (Entry & { first: boolean })[] {
  const [late, setLate] = useState(NOTHING);
  const answers = useMemo(
    () =>
      text
        ? contributions('paletteReaders').map(({ id, read }) => ({ id, answer: read(text) }))
        : [],
    [text],
  );
  useEffect(() => {
    let stale = false;
    const waiting = answers.filter(({ answer }) => answer instanceof Promise);
    if (!waiting.length) return;
    void Promise.all(
      waiting.map(async ({ id, answer }) => ({
        id,
        row: await Promise.resolve(answer).catch(() => null),
      })),
    ).then((list) => {
      if (!stale) setLate({ text, found: list.flatMap(({ id, row }) => (row ? { id, row } : [])) });
    });
    return () => {
      stale = true;
    };
  }, [answers, text]);
  return useMemo(() => {
    const now = answers.flatMap(({ id, answer }) =>
      answer && !(answer instanceof Promise) ? { id, row: answer } : [],
    );
    return [...now, ...(late.text === text ? late.found : [])].map(toEntry);
  }, [answers, late, text]);
}

/** The way forward when no row is what was wanted. */
export const fallbackEntries = (text: string): Entry[] =>
  contributions('paletteFallbacks').map(({ id, icon, title, run }) => {
    const name = title(text);
    return {
      key: `fallback ${id}`,
      kind: 'typed',
      title: name,
      detail: '',
      picture: () => createElement(icon, { size: 14, 'aria-hidden': true }),
      action: t('Find'),
      text: prepare(name),
      run: () => run(text),
    };
  });
