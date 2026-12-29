import { ListChecks } from 'lucide-react';
import { checksFromResponse } from '@/features/parts/checks';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { docOf, useDocs } from '@/state/docs';
import { useSends } from '@/state/send';
import { activeItem } from '@/state/tabs';
import { GroupChecks, RequestChecks } from './ChecksSection';
import { useCheckMark } from './results';
import { vietnamese } from './vietnamese';

/**
 * The open request that already has a response to build the table from. A gRPC call has a response too, but
 * no table.
 */
function answered(): string | null {
  const id = activeItem();
  if (!id || docOf(id)?.doc.kind !== 'request') return null;
  return useSends.getState().reports[id]?.response ? id : null;
}

const useCount = (id: string) =>
  useDocs(({ docs }) => {
    const doc = docs[id]?.doc;
    return doc && 'checks' in doc ? doc.checks.length : 0;
  });

const section = { id: 'checks', title: () => t('Checks'), order: 70, holds: ['checks'] };

export const checks: Feature = {
  id: 'checks',
  vietnamese,
  requestSections: [
    { ...section, component: RequestChecks, useMark: (id) => useCheckMark(id, useCount(id)) },
  ],
  groupSections: [{ ...section, component: GroupChecks, useMark: useCount }],
  commands: [
    {
      id: 'checks.fromResponse',
      title: () => t('Create checks from the response'),
      icon: ListChecks,
      menu: ['request', 135],
      enabled: () => answered() !== null,
      run: () => {
        const id = answered();
        if (id) return checksFromResponse(id);
      },
    },
  ],
  responseMenus: [
    {
      id: 'checks',
      order: 30,
      entries: (id, report) =>
        report.response
          ? [
              {
                label: t('Create checks from the response'),
                icon: ListChecks,
                onSelect: () => void checksFromResponse(id),
              },
            ]
          : [],
    },
  ],
};
