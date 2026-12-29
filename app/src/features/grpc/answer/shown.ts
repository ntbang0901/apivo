import { useDoc } from '@/state/docs';
import { useSends } from '@/state/send';
import { isStreaming, useCalls } from '../calls';
import { methodsOf, useDefinitions } from '../definitions';

/** The kind of the call shown: from the result, else from the selected method. */
function useKind(id: string) {
  const report = useSends((state) => state.reports[id]?.grpc?.kind);
  const method = useDoc<'grpc'>(id)?.method;
  const chosen = useDefinitions((all) =>
    methodsOf(all[id]?.view).find((one) => one.path === method),
  );
  return report ?? chosen?.kind ?? null;
}

/**
 * The message list is useful when the server sends many, and while the app is sending many. Once a client
 * stream is done there is only one reply, read in the Response section.
 */
export function useStreamShown(id: string): boolean {
  const kind = useKind(id);
  const report = useSends((state) => state.reports[id]?.id);
  const isRunning = useCalls((state) => id in state.running);
  const hasLog = useCalls(
    (state) => id in state.running || (report !== undefined && report in state.logs),
  );
  if (!hasLog) return false;
  return kind === 'serverStream' || kind === 'bidi' || (isRunning && isStreaming(kind));
}

/** There is a result, to see body, metadata and trailers. */
export function useAnswered(id: string): boolean {
  return useSends((state) => state.reports[id] !== undefined);
}
