import { FilePlus, FileText } from 'lucide-react';
import { useState } from 'react';
import { call } from '@/engine/client';
import { fileWritten } from '@/features/parts/fileStamp';
import { attempt } from '@/features/parts/items';
import { openFile } from '@/features/parts/openFile';
import { useLoaded } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { score } from '@/search/match';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { SearchField } from '@/ui/TextField';
import styles from './files.module.css';

export async function chooseFile(): Promise<void> {
  const path = await openDialog<string>((close) => <OtherFiles close={close} />);
  if (path) openFile(path);
}

/** File trong thư mục workspace mà không phải phần tử: `.gitignore`, dữ liệu CSV… */
function OtherFiles({ close }: { close: (path?: string) => void }) {
  const [query, setQuery] = useState('');
  const { value, problem } = useLoaded('files', () => call('file.list'));
  const shown = (value ?? []).filter((path) => !query || score(query, path) > 0);
  const wanted = query.trim();
  const canCreate = value !== null && wanted !== '' && !value.includes(wanted);
  const create = async () => {
    const made = await attempt(t("Couldn't create the file"), () =>
      call('file.create', { path: wanted }),
    );
    if (!made) return;
    fileWritten();
    close(made.path);
  };
  return (
    <Dialog
      title={t('Edit another file in the workspace')}
      size="md"
      onClose={() => close()}
      onSubmit={() => (shown[0] ? close(shown[0]) : void create())}
      submitLabel={shown.length || !canCreate ? t('Open') : t('Create file')}
      submitDisabled={!shown.length && !canCreate}
    >
      <SearchField
        label={t('Find a file, or type the name of a new one')}
        value={query}
        onChange={setQuery}
        autoFocus
      />
      {problem && <p>{problem}</p>}
      {value && !shown.length && !canCreate && <p>{t('No matching file.')}</p>}
      <ul className={styles.choices}>
        {shown.map((path) => (
          <li key={path}>
            <Button variant="ghost" icon={FileText} onClick={() => close(path)}>
              {path}
            </Button>
          </li>
        ))}
        {canCreate && (
          <li>
            <Button variant="ghost" icon={FilePlus} onClick={() => void create()}>
              {t('Create {path}', { path: wanted })}
            </Button>
          </li>
        )}
      </ul>
    </Dialog>
  );
}
