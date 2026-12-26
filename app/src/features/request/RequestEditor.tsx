import { Group, Panel, useDefaultLayout } from 'react-resizable-panels';
import { urlFlaw } from '@/editor/flaws';
import { layoutStorage } from '@/shell/areas';
import { editDoc, useDoc } from '@/state/docs';
import { useSettings } from '@/state/settings';
import { Divider } from '@/ui/Divider';
import { FlawNote } from '../parts/FlawNote';
import { ResponsePane } from '../response/ResponsePane';
import styles from './RequestEditor.module.css';
import { RequestHeader } from './RequestHeader';
import { RequestSections } from './RequestSections';
import { UrlBar } from './UrlBar';
import { readUrl, showUrl } from './url';

/** Khung soạn một request, kèm response của nó. */
export function RequestEditor({ id }: { id: string }) {
  const layout = useSettings((settings) => settings.requestLayout);
  return (
    <div className={styles.editor}>
      <RequestHeader id={id} />
      <UrlBar id={id} />
      <UrlFlaw id={id} />
      <Halves key={layout} id={id} across={layout === 'columns'} />
    </div>
  );
}

function UrlFlaw({ id }: { id: string }) {
  const doc = useDoc<'request'>(id);
  const flaw = doc && urlFlaw(showUrl(doc));
  if (!flaw) return null;
  return (
    <FlawNote flaw={flaw} onFix={(fixed) => editDoc<'request'>(id, (now) => readUrl(fixed, now))} />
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
