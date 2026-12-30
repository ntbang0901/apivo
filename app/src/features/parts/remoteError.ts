import { EngineError } from '@/engine/client';

/** What the engine says about a failed call to a sync server, as far as screens tell them apart. */
export function remoteDetail(
  error: unknown,
): { remote: string; need?: string | null; wrong?: boolean | null } | null {
  if (!(error instanceof EngineError)) return null;
  const detail = error.detail;
  if (!detail || typeof detail !== 'object' || Array.isArray(detail)) return null;
  return typeof detail.remote === 'string' ? (detail as { remote: string }) : null;
}
