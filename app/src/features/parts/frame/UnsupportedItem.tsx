import { FolderOpen } from 'lucide-react';
import { t } from '@/i18n';
import { kindTitle } from '@/shell/kinds';
import { useDocs } from '@/state/docs';
import { Button } from '@/ui/Button';
import { useCommon } from '../common';
import { revealFile } from '../items';
import { showUrl } from '../url';
import frame from './ItemFrame.module.css';
import { ItemHeader } from './ItemHeader';
import styles from './UnsupportedItem.module.css';

/** Khung của một file mà bản app này đọc được nhưng chưa soạn được. */
export function UnsupportedItem({ id }: { id: string }) {
  const doc = useCommon(id);
  const kind = useDocs(({ docs }) => docs[id]?.doc.kind);
  if (!doc || !kind) return null;
  return (
    <div className={frame.editor}>
      <ItemHeader id={id} />
      <div className={styles.body}>
        <input readOnly className={styles.address} aria-label={t('URL')} value={showUrl(doc)} />
        <p>{t("This version of the app can't edit {name} yet.", { name: kindTitle(kind) })}</p>
        <Button icon={FolderOpen} onClick={() => void revealFile(id)}>
          {t('Show file')}
        </Button>
      </div>
    </div>
  );
}
