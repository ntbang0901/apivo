/** Writes the way of connecting into the address, replacing any scheme there. */
export const withScheme = (url: string, tls: boolean): string =>
  (tls ? 'grpcs://' : 'grpc://') + url.trim().replace(/^[a-z][\w+.-]*:\/\//i, '');
