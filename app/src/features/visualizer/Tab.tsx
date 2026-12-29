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
  // After reopening the app this tab remains while the document is unread; without it sending fails.
  useEffect(() => void openDoc(id), [id]);
  if (report?.visualizer) {
    return <Page id={id} view={report.visualizer} isOwnTab />;
  }
  return (
    <EmptyState
      icon={ChartColumn}
      title={t('No page to show yet')}
      actions={
        <Button onClick={() => void sendRequest(id)} disabled={isSending}>
          {t('Send request')}
        </Button>
      }
    >
      {t("The page appears when the request's script calls pm.visualizer.set.")}
    </EmptyState>
  );
}

const titled = (id: string, name: string) => `${t('Visualize')} · ${nameOf({ id, name })}`;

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
