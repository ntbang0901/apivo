import { useEffect, useMemo, useState } from 'react';
import { useDoc } from '@/state/docs';
import { onEngine } from '@/state/events';
import { useLevels, useParent } from '@/state/inherited';
import { composeOf } from '@/state/send';
import { useSettings } from '@/state/settings';
import type { TabData } from '@/state/tabs';
import { useActiveEnvironment, useVariables } from '@/state/variables';
import { SnippetView } from './SnippetView';

/** Khung phải: request đang mở viết bằng ngôn ngữ khác. */
export function SnippetsPanel({ tab: { id } }: { tab: TabData }) {
  const doc = useDoc<'request'>(id);
  const parent = useParent(id);
  const levels = useLevels(id);
  const environment = useActiveEnvironment();
  const variables = useVariables(parent);
  const sending = useSettings(({ send }) => send);
  const [cookies, setCookies] = useState(0);
  useEffect(() => onEngine('cookiesChanged', () => setCookies((count) => count + 1)), []);
  // Đổi một trong những thứ này thì code cũng đổi, nên cần một `Compose` mới để viết lại.
  // biome-ignore lint/correctness/useExhaustiveDependencies: như trên
  const request = useMemo(
    () => composeOf(id),
    [id, doc, parent, levels, environment, variables, sending, cookies],
  );
  return <SnippetView request={request} variables={variables} />;
}
