import { ChevronDown } from 'lucide-react';
import type { Doc, GrpcDoc, RequestDoc } from '@/engine/api';
import { t } from '@/i18n';
import { docOf, type OpenDoc, rewrite } from '@/state/docs';
import { newDraft } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { Menu } from '@/ui/Menu';
import { undoable } from '../../parts/undo';
import { blankGrpc, requestFromGrpc } from '../blank';
import styles from './AddressBar.module.css';

/** An empty request switching kind is still an empty draft, so closing it asks nothing. */
function change(open: OpenDoc, next: Doc): void {
  const { id } = open;
  const before = open.doc as GrpcDoc & { kind: 'grpc' };
  const blank = open.blank && requestFromGrpc(blankGrpc() as GrpcDoc & { kind: 'grpc' });
  rewrite({ ...open, doc: next, ...(blank && { blank }) });
  undoable(t('Changed to {name}', { name: 'HTTP' }), () => {
    const now = docOf(id);
    if (!now) return;
    const { name, description, tags, url, headers, auth } = now.doc as RequestDoc;
    const converted = next as RequestDoc;
    rewrite({
      ...now,
      ...(open.blank && { blank: open.blank }),
      doc: {
        ...before,
        name,
        description,
        tags,
        auth,
        metadata: headers,
        url: url === converted.url ? before.url : url,
      },
    });
  });
}

/** The request's kind label, with the way to switch to HTTP. */
export function KindMenu({ id }: { id: string }) {
  return (
    <Menu
      items={() => {
        const open = docOf(id);
        if (open?.doc.kind !== 'grpc') return [];
        const next = requestFromGrpc(open.doc);
        return [
          { label: 'gRPC', checked: true, onSelect: () => {} },
          '-',
          { heading: t('Other kinds') },
          {
            // A request already in a file cannot switch in place, because the gRPC part would be lost.
            label: open.saved ? t('New {name} from this request', { name: 'HTTP' }) : 'HTTP',
            onSelect: () => {
              if (open.saved) {
                const parent = nodeOf(id)?.parent ?? null;
                newDraft(next, parent, { after: { type: 'item', id } });
                return;
              }
              change(open, next);
            },
          },
        ];
      }}
    >
      <button type="button" className={styles.kind} aria-label={t('Request type: gRPC')}>
        gRPC
        <ChevronDown size={13} aria-hidden />
      </button>
    </Menu>
  );
}
