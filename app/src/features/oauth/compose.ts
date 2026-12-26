import type { AuthDoc, Compose } from '@/engine/api';
import { grantOf } from '@/features/parts/oauth/kinds';
import { blankRequest } from '@/state/blank';
import { docOf } from '@/state/docs';
import { composeOf } from '@/state/send';
import { activeEnvironment } from '@/state/variables';

/**
 * Nơi cần token, ở dạng phần ruột đọc được. `id` là request, folder hay collection đang sửa, `auth`
 * trống là lấy của cấp trên.
 */
export function composeAuth(
  id: string | null,
  auth: AuthDoc | null,
  place: string | null,
): Compose {
  const own = id ? composeOf(id) : null;
  const name = (id && docOf(id)?.doc.name) || '';
  // Phần còn lại của request không liên quan tới việc lấy token, mà body thì có thể rất lớn.
  const doc = blankRequest({ name, auth, ...(own ? { settings: own.doc.settings } : {}) });
  if (own) return { ...own, doc };
  const environment = activeEnvironment();
  return { doc, ...(place ? { parent: place } : {}), ...(environment ? { environment } : {}) };
}

const BY_ITSELF = ['client_credentials', 'password_credentials', 'password'];

/** Phải có người bấm đăng nhập thì mới có token. */
export const needsPerson = (auth: AuthDoc): boolean => !BY_ITSELF.includes(grantOf(auth));
