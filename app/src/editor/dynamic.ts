import { useEffect, useState } from 'react';
import type { DynamicVariable } from '@/engine/api';
import { call } from '@/engine/client';

export type { DynamicVariable };

let known: DynamicVariable[] | null = null;

/** Các biến có sẵn như `{{$guid}}`. Danh sách nằm trong phần ruột nên chỉ hỏi một lần. */
export function useDynamicVariables(): DynamicVariable[] {
  const [list, setList] = useState(known ?? []);
  useEffect(() => {
    if (known) return;
    call('variables.dynamic')
      .then((found) => {
        known = found;
        setList(found);
      })
      .catch(() => {});
  }, []);
  return list;
}
