import { useEffect, useState } from 'react';
import type { VariableUses } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { editedDocs } from '@/state/docs';

export interface Wanted {
  scope: string;
  name: string;
  /** Tên mới, khi đã có một tên dùng được. */
  to?: string | undefined;
  others?: string[];
}

/** Gõ nhanh thì chỉ xem trước tên cuối cùng. */
const TYPING = 120;

export const findUses = ({ scope, name, to, others = [] }: Wanted): Promise<VariableUses> =>
  call('variables.uses', { scope, name, others, drafts: editedDocs(), ...(to ? { to } : {}) });

interface Found {
  key: string;
  uses: VariableUses | null;
  problem: string | null;
}

/** `fresh` là `false` khi kết quả đang hiện còn là của tên gõ trước đó. */
export function useUses(wanted: Wanted) {
  const key = JSON.stringify(wanted);
  const [found, setFound] = useState<Found>({ key: '', uses: null, problem: null });
  const isFirst = found.key === '';
  useEffect(() => {
    let isLast = true;
    const look = async () => {
      try {
        const uses = await findUses(JSON.parse(key));
        if (isLast) setFound({ key, uses, problem: null });
      } catch (error) {
        if (isLast) setFound({ key, uses: null, problem: errorMessage(error) });
      }
    };
    const timer = setTimeout(look, isFirst ? 0 : TYPING);
    return () => {
      isLast = false;
      clearTimeout(timer);
    };
  }, [key, isFirst]);
  return { ...found, fresh: found.key === key };
}
