import { useMemo } from 'react';
import type { ViewOf } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { EmptyState } from '@/ui/Notice';
import { type TableSource, VirtualTable } from '../../../parts/table/VirtualTable';

/** A table built from a JSON array of objects, CSV or TSV. */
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
        <EmptyState title={t("This content isn't a table")}>
          {t('A table needs a list of objects, or CSV with fewer than 500 columns.')}
        </EmptyState>
      }
    />
  );
}
