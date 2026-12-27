import { useEffect } from 'react';
import type { ViewOf } from '@/engine/api';
import { call } from '@/engine/client';
import { isJson } from '../kinds';
import type { Body } from '../useBody';

/** Giá trị trong bảng hiện trên một dòng, nên lấy từ bản chưa thụt vào. */
export const withoutIndent = ({ indent: _, ...view }: ViewOf): ViewOf => view;

/** Đọc cả body thành bảng thì tốn, nên chỉ thử khi nó chưa quá lớn. */
const MOST_TABLE = 60 * 1024 * 1024;

/** JSON và SVG chỉ xem trước được khi nội dung cụ thể cho phép. */
export function useTableCheck(body: Body | null, onCheck: (hasPreview: boolean) => void): void {
  useEffect(() => {
    // Chữ base64 không nói gì về việc nội dung có xem trước được không.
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
