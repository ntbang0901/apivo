import { useContext } from 'react';
import { ItemContext } from '@/editor/place';
import type { AuthDoc } from '@/engine/api';
import { isFromProfile } from '@/features/parts/oauth/aws';
import { grantOf } from '@/features/parts/oauth/kinds';
import { composeAuth } from './compose';
import { LoginRequestToken } from './LoginRequestToken';
import { TokenCard } from './TokenCard';

/** A request using the collection's OAuth still sees whether it has a token, and can get one right there. */
export function InheritedToken({ auth, place }: { auth: AuthDoc; place: string | null }) {
  const id = useContext(ItemContext);
  if (auth.type === 'loginRequest') {
    // The sign-in request itself is sent without a token.
    if (!auth.request || auth.request === id) return null;
    return <LoginRequestToken request={composeAuth(id, null, place)} />;
  }
  const isManaged =
    isFromProfile(auth) || (auth.type === 'oauth2' && grantOf(auth) && !auth.accessToken);
  if (!isManaged) return null;
  return <TokenCard auth={auth} request={composeAuth(id, null, place)} />;
}
