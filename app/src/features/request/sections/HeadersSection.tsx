import { editCommon, useCommon } from '@/features/parts/common';
import { HeadersEditor } from '@/features/parts/HeadersEditor';
import { t } from '@/i18n';
import { useDocs } from '@/state/docs';
import { useHeldScroll } from '@/state/held';
import { inheritedHeaders, useLevels, useParent } from '@/state/inherited';
import { useMemory } from '@/state/memory';
import { usePreview } from '@/state/preview';
import { useVariables } from '@/state/variables';
import { AutoHeaders, AutoToggle, sentByApp } from './AutoHeaders';
import { HANDSHAKE } from './handshake';
import styles from './sections.module.css';

const setByApp = (name: string) =>
  name.trim().toLowerCase() in HANDSHAKE
    ? t('The app sets this header itself when opening a WebSocket, so this row is not sent')
    : null;

/** Số trên tab: mọi header sẽ được gửi, kể cả những header app tự thêm hay nhận từ cấp trên. */
export function useHeaderCount(id: string): number {
  const rows = useCommon(id)?.headers ?? [];
  const preview = usePreview(id);
  const typed = rows.filter((row) => row.enabled && row.name.trim() !== '');
  const own = new Set(typed.map((row) => row.name.trim().toLowerCase()));
  const added = preview ? sentByApp(preview, own).length : 0;
  return typed.length + added;
}

export function HeadersSection({ id }: { id: string }) {
  const doc = useCommon(id);
  const isRequest = useDocs(({ docs }) => docs[id]?.doc.kind === 'request');
  const isSocket = useDocs(({ docs }) => docs[id]?.doc.kind === 'websocket');
  const variables = useVariables(useParent(id));
  const levels = useLevels(id);
  const preview = usePreview(id);
  const [open, setOpen] = useMemory('auto headers', false, 'app');
  const scroll = useHeldScroll(`request headers ${id}`);
  if (!doc) return null;
  const inherited = inheritedHeaders(levels, doc.headers);
  const given = new Set(inherited.map(({ value }) => value.name.trim().toLowerCase()));
  const count = preview ? sentByApp(preview, given).length : 0;
  const replaced = new Set(
    preview?.headers.filter(({ replaces }) => replaces).map(({ name }) => name.toLowerCase()),
  );
  const shown = (isRequest || isSocket) && preview;
  return (
    <div ref={scroll} className={styles.page}>
      <HeadersEditor
        rows={doc.headers}
        onChange={(headers) => editCommon(id, { headers })}
        variables={variables}
        inherited={inherited}
        replaced={replaced}
        {...(isSocket && { ignored: setByApp })}
        {...(shown && {
          tools: <AutoToggle open={open} count={count} onToggle={() => setOpen(!open)} />,
        })}
        below={open && shown && <AutoHeaders id={id} preview={preview} />}
      />
    </div>
  );
}
