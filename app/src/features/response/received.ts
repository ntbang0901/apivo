import type { SendReport } from '@/engine/api';

/**
 * Header plus body size as on the wire, before decompression. An example shown for viewing went nowhere, so
 * it uses the body size.
 */
export function receivedBytes({ hops, response }: SendReport): number {
  if (!response) return 0;
  return hops.length ? response.headerBytes + response.bodyBytes : response.size;
}
