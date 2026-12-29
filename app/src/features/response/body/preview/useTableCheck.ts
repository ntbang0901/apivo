import { useEffect } from 'react';
import type { ViewOf } from '@/engine/api';
import { call } from '@/engine/client';
import { isJson } from '../kinds';
import type { Body } from '../useBody';

/** Values in a table show on one line, so they come from the unindented version. */
export const withoutIndent = ({ indent: _, ...view }: ViewOf): ViewOf => view;

/** Reading the whole body into a table is costly, so only try when it is not too large. */
const MOST_TABLE = 60 * 1024 * 1024;

/** JSON and SVG can only be previewed when their actual content allows. */
export function useTableCheck(body: Body | null, onCheck: (hasPreview: boolean) => void): void {
  useEffect(() => {
    // The base64 text says nothing about whether the content can be previewed.
    if (!body || body.wanted.view.base64) return;
    const { info, wanted } = body;
    if (!isJson(info.kind)) return onCheck(info.svg);
    if (info.length > MOST_TABLE) return onCheck(false);
    let stale = false;
    call('response.table', {
      view: withoutIndent(wanted.view),
      descending: false,
      filter: '',
      from: 0,
      count: 0,
    }).then(
      (table) => !stale && onCheck(table !== null),
      () => !stale && onCheck(false),
    );
    return () => {
      stale = true;
    };
  }, [body, onCheck]);
}
