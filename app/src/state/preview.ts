import { useEffect, useState } from 'react';
import type { PreviewView } from '@/engine/api';
import { call } from '@/engine/client';
import { useDoc } from './docs';
import { useParent } from './inherited';
import { composeOf } from './send';
import { useActiveEnvironment, useVariables } from './variables';

const DELAY = 200;

/** Request sẽ thật sự được gửi: đã thay biến, đã có xác thực và các header app tự thêm. */
export function usePreview(id: string): PreviewView | null {
  const doc = useDoc<'request'>(id);
  const parent = useParent(id);
  const environment = useActiveEnvironment();
  const variables = useVariables(parent);
  const [view, setView] = useState<PreviewView | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: những thứ này đổi thì kết quả cũng đổi
  useEffect(() => {
    let stale = false;
    const timer = setTimeout(async () => {
      const request = composeOf(id);
      const next = request && (await call('request.preview', request).catch(() => null));
      if (!stale) setView(next);
    }, DELAY);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [id, doc, parent, environment, variables]);
  return view;
}
