import { Group, Panel, useDefaultLayout } from 'react-resizable-panels';
import { layoutStorage } from '@/shell/areas';
import { useSettings } from '@/state/settings';
import { Divider } from '@/ui/Divider';
import { ResponsePane } from '../response/ResponsePane';
import { LostOrigin } from './linked/LostOrigin';
import styles from './RequestEditor.module.css';
import { RequestHeader } from './RequestHeader';
import { RequestSections } from './RequestSections';
import { UrlBar } from './UrlBar';

/** Khung soạn một request, kèm response của nó. */
export function RequestEditor({ id }: { id: string }) {
  const layout = useSettings((settings) => settings.requestLayout);
  return (
    <div className={styles.editor}>
      <LostOrigin id={id} />
      <RequestHeader id={id} />
      <UrlBar id={id} />
      <Halves key={layout} id={id} across={layout === 'columns'} />
    </div>
  );
}

function Halves({ id, across }: { id: string; across: boolean }) {
  const layout = useDefaultLayout({
    id: across ? 'request columns' : 'request rows',
    storage: layoutStorage,
  });
  return (
    <Group className={styles.halves} orientation={across ? 'horizontal' : 'vertical'} {...layout}>
      <Panel id="request" minSize={across ? 300 : 90}>
        <RequestSections id={id} />
      </Panel>
      <Divider />
      <Panel id="response" minSize={across ? 260 : 90}>
        <ResponsePane id={id} />
      </Panel>
    </Group>
  );
}
