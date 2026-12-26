import { useCallback, useEffect, useState } from 'react';
import type { JsonValue, SnippetTarget } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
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

let known: SnippetTarget[] = [];

/** Danh sách nằm trong phần ruột và không đổi, nên chỉ hỏi tới khi có. */
export function useTargets() {
  const [targets, setTargets] = useState(known);
  const [problem, setProblem] = useState<string | null>(null);
  const load = useCallback(async () => {
    if (known.length) return;
    try {
      known = await call('snippet.targets');
      setTargets(known);
      setProblem(null);
    } catch (error) {
      setProblem(errorMessage(error));
    }
  }, []);
  useEffect(() => void load(), [load]);
  return { targets, problem, retry: load };
}
