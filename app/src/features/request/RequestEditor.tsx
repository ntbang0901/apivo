import { urlFlaw } from '@/editor/flaws';
import { editDoc, useDoc } from '@/state/docs';
import { FlawNote } from '../parts/FlawNote';
import { readUrl, showUrl } from '../parts/url';
import { Halves } from './Halves';
import { LostOrigin } from './linked/LostOrigin';
import styles from './RequestEditor.module.css';
import { RequestHeader } from './RequestHeader';
import { UrlBar } from './UrlBar';

/** Khung soạn một request, kèm response của nó. */
export function RequestEditor({ id }: { id: string }) {
  return (
    <div className={styles.editor}>
      <LostOrigin id={id} />
      <RequestHeader id={id} />
      <UrlBar id={id} />
      <UrlFlaw id={id} />
      <Halves id={id} />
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
