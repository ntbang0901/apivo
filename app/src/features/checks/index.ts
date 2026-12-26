import { ListChecks } from 'lucide-react';
import { checksFromResponse } from '@/features/parts/checks';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { useDocs } from '@/state/docs';
import { useSends } from '@/state/send';
import { activeItem } from '@/state/tabs';
import { GroupChecks, RequestChecks } from './ChecksSection';
import { english } from './english';
import { useCheckMark } from './results';

/** Request đang mở mà đã có response để dựng bảng. */
function answered(): string | null {
  const id = activeItem();
  return id && useSends.getState().reports[id]?.response ? id : null;
}

const useCount = (id: string) =>
  useDocs(({ docs }) => {
    const doc = docs[id]?.doc;
    return doc && doc.kind !== 'environment' ? doc.checks.length : 0;
  });

const section = { id: 'checks', title: () => t('Kiểm tra§bảng'), order: 45, holds: ['checks'] };

export const checks: Feature = {
  id: 'checks',
  english,
  requestSections: [
    { ...section, component: RequestChecks, useMark: (id) => useCheckMark(id, useCount(id)) },
  ],
  groupSections: [{ ...section, component: GroupChecks, useMark: useCount }],
  commands: [
    {
      id: 'checks.fromResponse',
      title: () => t('Tạo kiểm tra từ response'),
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
                label: t('Tạo kiểm tra từ response'),
                icon: ListChecks,
                onSelect: () => void checksFromResponse(id),
              },
            ]
          : [],
    },
  ],
};
