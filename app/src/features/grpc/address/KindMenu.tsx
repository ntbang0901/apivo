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

/** Request trống đổi loại vẫn là nháp trống, đóng lại thì không phải hỏi. */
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

/** Nhãn loại của request, kèm đường đổi sang HTTP. */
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
            // Request đã có file thì không đổi tại chỗ, vì phần gRPC sẽ mất theo.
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
