import type { AuthDoc, Compose } from '@/engine/api';
import { grantOf } from '@/features/parts/oauth/kinds';
import { blankRequest } from '@/state/blank';
import { docOf } from '@/state/docs';
import { composeOf } from '@/state/send';
import { activeEnvironment } from '@/state/variables';

/**
 * Where a token is needed, as the engine reads it. `id` is the request, folder or collection being edited; an
 * empty `auth` means inherit.
 */
export function composeAuth(
  id: string | null,
  auth: AuthDoc | null,
  place: string | null,
): Compose {
  const own = id ? composeOf(id) : null;
  const name = (id && docOf(id)?.doc.name) || '';
  // The rest of the request has nothing to do with getting a token, and the body can be very large.
  const doc = blankRequest({ name, auth, ...(own ? { settings: own.doc.settings } : {}) });
  if (own) return { ...own, doc };
  const environment = activeEnvironment();
  return { doc, ...(place ? { parent: place } : {}), ...(environment ? { environment } : {}) };
}

const BY_ITSELF = ['client_credentials', 'password_credentials', 'password'];

/** Someone has to press sign in to get a token. */
export const needsPerson = (auth: AuthDoc): boolean => !BY_ITSELF.includes(grantOf(auth));
