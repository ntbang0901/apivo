/**
 * The address a displayed page asks to open in the external browser. The request comes from untrusted
 * JavaScript, so only web and mail addresses are accepted, never ones pointing back at the app.
 */
export function requestedLink(message: unknown): string | null {
  if (typeof message !== 'object' || message === null) return null;
  const { open } = message as { open?: unknown };
  if (typeof open !== 'string') return null;
  try {
    const url = new URL(open);
    if (!['http:', 'https:', 'mailto:'].includes(url.protocol)) return null;
    return url.origin === location.origin ? null : url.href;
  } catch {
    return null;
  }
}

/** The page introduces its channel with this message. */
export const isHandshake = (message: unknown): boolean =>
  (message as { s1post?: unknown } | null)?.s1post === 'visualizer';
