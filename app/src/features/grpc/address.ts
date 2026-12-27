/** Ghi hẳn cách nối vào địa chỉ, thay scheme đang có nếu có. */
export const withScheme = (url: string, tls: boolean): string =>
  (tls ? 'grpcs://' : 'grpc://') + url.trim().replace(/^[a-z][\w+.-]*:\/\//i, '');
