import { useMemo } from 'react';
import type { ViewOf } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { EmptyState } from '@/ui/Notice';
import { type TableSource, VirtualTable } from '../../../parts/table/VirtualTable';

/** Bảng dựng từ JSON là mảng object, CSV hoặc TSV. */
export function TableView({ view }: { view: ViewOf }) {
  const source = useMemo<TableSource>(
    () => ({
      key: JSON.stringify(view),
      load: (from, count, order) => call('response.table', { view, ...order, from, count }),
      row: (index) => call('response.row', { view, index }),
    }),
    [view],
  );
  return (
    <VirtualTable
      source={source}
      notTable={
        <EmptyState title={t('Nội dung này không có dạng bảng')}>
          {t('Bảng cần một danh sách các object, hoặc CSV có dưới 500 cột.')}
        </EmptyState>
      }
    />
  );
}
