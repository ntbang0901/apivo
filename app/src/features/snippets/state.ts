import { useEffect, useState } from 'react';
import type { JsonValue, SnippetTarget } from '@/engine/api';
import { call } from '@/engine/client';
import { recall, useMemory } from '@/state/memory';

/** Cách viết người dùng đã chọn cho từng đích, chỉ gồm những mục khác mặc định. */
type Styles = Record<string, Record<string, JsonValue>>;

const NO_STYLES: Styles = {};
export const CURL = 'curl';

export const useTarget = () => useMemory('snippet target', CURL, 'app');
export const useStyles = () => useMemory('snippet styles', NO_STYLES, 'app');
export const useResolve = () => useMemory('snippet resolve', true, 'app');

/** Lựa chọn đang dùng, cho nơi cần code mà không mở khung. */
export const choicesFor = (target: string) => ({
  target,
  options: recall('snippet styles', NO_STYLES, 'app')[target] ?? {},
  resolve: recall('snippet resolve', true, 'app'),
});

let known: SnippetTarget[] | null = null;

/** Danh sách nằm trong phần ruột nên chỉ hỏi một lần. */
export function useTargets(): SnippetTarget[] {
  const [list, setList] = useState(known ?? []);
  useEffect(() => {
    if (known) return;
    call('snippet.targets')
      .then((found) => {
        known = found;
        setList(found);
      })
      .catch(() => {});
  }, []);
  return list;
}
