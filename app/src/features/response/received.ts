import type { SendReport } from '@/engine/api';

/**
 * Cỡ header cộng body như đã đi qua mạng, tức là trước khi giải nén. Ví dụ hiện ra để xem thì chưa
 * đi đâu cả, nên lấy cỡ của body.
 */
export function receivedBytes({ hops, response }: SendReport): number {
  if (!response) return 0;
  return hops.length ? response.headerBytes + response.bodyBytes : response.size;
}
