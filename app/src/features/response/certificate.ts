import type { ConnectionView } from '@/engine/api';

/** Chứng chỉ có điều người dùng nên biết, dù app vẫn nối được. */
export function certificateProblem(connection: ConnectionView | null | undefined): boolean {
  const tls = connection?.tls;
  return Boolean(
    tls?.verifyError ||
      tls?.certificates[0]?.problems.length ||
      tls?.client?.certificate?.problems.length,
  );
}
