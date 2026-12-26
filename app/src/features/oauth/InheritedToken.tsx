import { useContext } from 'react';
import { ItemContext } from '@/editor/place';
import type { AuthDoc } from '@/engine/api';
import { isFromProfile } from '@/features/parts/oauth/aws';
import { grantOf } from '@/features/parts/oauth/kinds';
import { composeAuth } from './compose';
import { TokenCard } from './TokenCard';

/** Request dùng OAuth của collection vẫn thấy mình có token chưa, và lấy được ngay tại chỗ. */
export function InheritedToken({ auth, place }: { auth: AuthDoc; place: string | null }) {
  const id = useContext(ItemContext);
  const isManaged =
    isFromProfile(auth) || (auth.type === 'oauth2' && grantOf(auth) && !auth.accessToken);
  if (!isManaged) return null;
  return <TokenCard auth={auth} request={composeAuth(id, null, place)} />;
}
