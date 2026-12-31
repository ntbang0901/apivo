import { useRef, useState } from 'react';
import type { SpecMatch } from '@/engine/api';
import { call } from '@/engine/client';
import { useLoaded } from '@/features/parts/useLoaded';

/**
 * The comparison, made again when the user matches a request, agrees to a download or asks to retry.
 * While it is made again the last one stays on screen, but `isWaiting` says not to act on it.
 */
export function useComparison(collection: string, source: string | undefined) {
  const [asked, setAsked] = useState({ turn: 0, allow: false, matches: [] as SpecMatch[] });
  const { value, problem } = useLoaded(JSON.stringify([collection, source, asked]), () =>
    call('spec.compare', {
      collection,
      ...(source !== undefined && { source }),
      ...(asked.allow && { allow: true }),
      matches: asked.matches,
    }),
  );
  const last = useRef(value);
  if (value) last.current = value;
  return {
    comparison: problem ? null : (value ?? last.current),
    problem,
    isWaiting: !value && !problem,
    retry: () => setAsked((now) => ({ ...now, turn: now.turn + 1 })),
    allow: () => setAsked((now) => ({ ...now, allow: true })),
    match: (at: string, request: string) =>
      setAsked((now) => ({
        ...now,
        matches: [...now.matches.filter((one) => one.at !== at), { at, request }],
      })),
  };
}
