import { useCallback, useEffect, useState } from 'react';
import { COMMAND, OLD_NAME } from '@/brand/name';
import type { JsonValue, SnippetTarget } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { recall, useMemory } from '@/state/memory';

/** The style chosen per target, only entries differing from default. */
type Styles = Record<string, Record<string, JsonValue>>;

const NO_STYLES: Styles = {};
export const CURL = 'curl';

/** A choice remembered from before the app was renamed names the app's own command the old way. */
const current = (target: string) => (target === OLD_NAME ? COMMAND : target);

const currentStyles = (styles: Styles): Styles => {
  const earlier = styles[OLD_NAME];
  return earlier && !styles[COMMAND] ? { ...styles, [COMMAND]: earlier } : styles;
};

/** Converting from a cURL command wants another language, so it is remembered separately. */
export function useTarget(fromCurl: boolean) {
  const [chosen, choose] = useMemory(
    fromCurl ? 'curl target' : 'snippet target',
    fromCurl ? 'python-requests' : CURL,
    'app',
  );
  return [current(chosen), choose] as const;
}
export function useStyles() {
  const [styles, setStyles] = useMemory('snippet styles', NO_STYLES, 'app');
  return [currentStyles(styles), setStyles] as const;
}
export const useResolve = () => useMemory('snippet resolve', true, 'app');

/** The code pane just opened by key starts at the copy button. */
export const focusCopy = { wanted: false };

/** The choice in use, for places needing code without opening the panel. */
export const choicesFor = (target: string) => ({
  target,
  options: currentStyles(recall('snippet styles', NO_STYLES, 'app'))[target] ?? {},
  resolve: recall('snippet resolve', true, 'app'),
});

let known: SnippetTarget[] = [];

/** The list is in the engine and does not change, so ask only until there is one. */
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
