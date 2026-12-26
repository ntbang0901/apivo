import { urlFlaw } from '@/editor/flaws';
import { editDoc, useDoc } from '@/state/docs';
import { useSends } from '@/state/send';
import { FlawNote } from '../parts/FlawNote';
import { ItemFrame } from '../parts/frame/ItemFrame';
import { readUrl, showUrl } from '../parts/url';
import { ResponsePane } from '../response/ResponsePane';
import { LinkChip } from './linked/LinkChip';
import { LinkLine } from './linked/LinkLine';
import { LostOrigin } from './linked/LostOrigin';
import { UrlBar } from './UrlBar';

/** Khung soạn một request, kèm response của nó. */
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
  const flaw = doc && urlFlaw(showUrl(doc));
  if (!flaw) return null;
  return (
    <FlawNote flaw={flaw} onFix={(fixed) => editDoc<'request'>(id, (now) => readUrl(fixed, now))} />
  );
}
