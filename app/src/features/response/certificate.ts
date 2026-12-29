import type { ConnectionView } from '@/engine/api';

/** The certificate has something the user should know, although the app still connected. */
export function certificateProblem(connection: ConnectionView | null | undefined): boolean {
  const tls = connection?.tls;
  return Boolean(
    tls?.verifyError ||
      tls?.certificates[0]?.problems.length ||
      tls?.client?.certificate?.problems.length,
  );
}
