import { useContext } from 'react';
import { ItemContext } from '@/editor/place';
import type { AuthDoc } from '@/engine/api';
import { grantOf } from '@/features/parts/oauth/kinds';
import { composeAuth } from './compose';
import { TokenCard } from './TokenCard';

/** Request dùng OAuth của collection vẫn thấy mình có token chưa, và lấy được ngay tại chỗ. */
export function InheritedToken({ auth, place }: { auth: AuthDoc; place: string | null }) {
  const id = useContext(ItemContext);
  if (!grantOf(auth) || auth.accessToken) return null;
  return <TokenCard auth={auth} request={composeAuth(id, null, place)} />;
}
