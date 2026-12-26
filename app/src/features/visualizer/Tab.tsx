import { ChartColumn } from 'lucide-react';
import { useEffect } from 'react';
import { t } from '@/i18n';
import { docOf, openDoc, useDocs } from '@/state/docs';
import { shownName } from '@/state/drafts';
import { sendRequest, useSends } from '@/state/send';
import type { TabData } from '@/state/tabs';
import { nameOf, useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import { Page } from './Page';

export function VisualizerTab({ tab: { id } }: { tab: TabData }) {
  const report = useSends((state) => state.reports[id]);
  const isSending = useSends((state) => id in state.sending);
  // Mở lại app thì tab này còn mà tài liệu chưa đọc, thiếu nó thì không gửi được.
  useEffect(() => void openDoc(id), [id]);
  if (report?.visualizer) {
    return <Page id={id} report={report} view={report.visualizer} isOwnTab />;
  }
  return (
    <EmptyState
      icon={ChartColumn}
      title={t('Chưa có trang để hiện')}
      actions={
        <Button onClick={() => void sendRequest(id)} disabled={isSending}>
          {t('Gửi request')}
        </Button>
      }
    >
      {t('Trang hiện ra khi script của request gọi pm.visualizer.set.')}
    </EmptyState>
  );
}

const titled = (id: string, name: string) => `${t('Hiển thị')} · ${nameOf({ id, name })}`;

export function tabName({ id }: TabData): string {
  const open = docOf(id);
  return titled(id, open ? shownName(open) : (useTree.getState().nodes[id]?.name ?? ''));
}

export function VisualizerLabel({ tab: { id } }: { tab: TabData }) {
  const open = useDocs(({ docs }) => docs[id]);
  const node = useTree(({ nodes }) => nodes[id]);
  return (
    <>
      <ChartColumn size={14} aria-hidden />
      <span>{titled(id, open ? shownName(open) : (node?.name ?? ''))}</span>
    </>
  );
}
