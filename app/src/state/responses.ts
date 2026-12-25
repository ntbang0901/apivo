import { useEffect, useState } from 'react';
import type { ResponseText } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';

const KEPT = 12;
const cache = new Map<string, ResponseText>();

function remember(key: string, text: ResponseText): void {
  cache.set(key, text);
  const [oldest] = cache.keys();
  if (cache.size > KEPT && oldest !== undefined) cache.delete(oldest);
}

type Reading = { text: ResponseText | null; problem: string | null };

/**
 * Body của một response dưới dạng chữ. Có `indent` thì là bản đã làm đẹp. `id` trống nghĩa là
 * chưa cần đọc.
 */
export function useResponseText(id: string | null, indent: string | null): Reading {
  const key = `${id} ${indent}`;
  const [state, setState] = useState<Reading & { key: string }>({
    key: '',
    text: null,
    problem: null,
  });
  useEffect(() => {
    if (!id || cache.has(key)) return;
    let stale = false;
    const show = (next: Reading) => !stale && setState({ key, ...next });
    call('response.text', indent === null ? { id } : { id, indent }).then(
      (text) => {
        remember(key, text);
        show({ text, problem: null });
      },
      (error) => show({ text: null, problem: errorMessage(error) }),
    );
    return () => {
      stale = true;
    };
  }, [id, indent, key]);
  const known = cache.get(key);
  if (known) return { text: known, problem: null };
  return state.key === key ? state : { text: null, problem: null };
}
