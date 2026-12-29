import { urlFlaw } from '@/editor/flaws';
import { t } from '@/i18n';
import { contributions, type ItemKind } from '@/shell/registry';
import { editDoc, useDoc } from '@/state/docs';
import { useSends } from '@/state/send';
import { Button } from '@/ui/Button';
import { FlawNote } from '../parts/FlawNote';
import { ItemFrame } from '../parts/frame/ItemFrame';
import { readUrl, showUrl } from '../parts/url';
import { ResponsePane } from '../response/ResponsePane';
import { LinkChip } from './linked/LinkChip';
import { LinkLine } from './linked/LinkLine';
import { LostOrigin } from './linked/LostOrigin';
import { turnInto } from './otherKinds';
import styles from './RequestEditor.module.css';
import { UrlBar } from './UrlBar';

/** The editor of a request, with its response. */
export function RequestEditor({ id }: { id: string }) {
  const isSending = useSends(({ sending }) => id in sending);
  return (
    <ItemFrame
      id={id}
      notice={<LostOrigin id={id} />}
      badge={<LinkChip id={id} />}
      address={
        <>
          <UrlBar id={id} />
          <UrlFlaw id={id} />
        </>
      }
      underSections={(section) => <LinkLine id={id} section={section} />}
      answer={<ResponsePane id={id} />}
      busy={isSending}
    />
  );
}

function UrlFlaw({ id }: { id: string }) {
  const doc = useDoc<'request'>(id);
  if (!doc) return null;
  const url = showUrl(doc);
  const other = contributions('itemKinds').find(({ claims }) => claims?.(url));
  if (other) return <OtherKind id={id} kind={other} says={other.claims?.(url) ?? ''} />;
  const flaw = urlFlaw(url);
  if (!flaw) return null;
  return (
    <FlawNote flaw={flaw} onFix={(fixed) => editDoc<'request'>(id, (now) => readUrl(fixed, now))} />
  );
}

/** The typed address belongs to another item kind, so offer switching. */
function OtherKind({ id, kind, says }: { id: string; kind: ItemKind; says: string }) {
  return (
    <div className={styles.other} role="status">
      <span>{says}</span>
      <Button size="sm" onClick={() => turnInto(id, kind.kind)}>
        {t('Change to {name}', { name: kind.title() })}
      </Button>
    </div>
  );
}
