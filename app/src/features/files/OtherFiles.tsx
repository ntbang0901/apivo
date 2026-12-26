import { FileText } from 'lucide-react';
import { useState } from 'react';
import { call } from '@/engine/client';
import { openFile } from '@/features/parts/openFile';
import { useLoaded } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { score } from '@/search/match';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { SearchField } from '@/ui/TextField';
import styles from './files.module.css';

export function chooseFile(): void {
  void openDialog((close) => <OtherFiles close={() => close()} />);
}

/** File trong thư mục workspace mà không phải phần tử: `.gitignore`, dữ liệu CSV… */
function OtherFiles({ close }: { close: () => void }) {
  const [query, setQuery] = useState('');
  const { value, problem } = useLoaded('files', () => call('file.list'));
  const shown = (value ?? []).filter((path) => !query || score(query, path) > 0);
  const open = (path: string) => {
    close();
    openFile(path);
  };
  return (
    <Dialog
      title={t('Sửa file khác trong workspace')}
      size="md"
      onClose={close}
      onSubmit={() => shown[0] && open(shown[0])}
      submitLabel={t('Mở§nút')}
      submitDisabled={!shown.length}
    >
      <SearchField label={t('Tìm file')} value={query} onChange={setQuery} autoFocus />
      {problem && <p>{problem}</p>}
      {value && !shown.length && <p>{t('Không có file nào khớp.')}</p>}
      <ul className={styles.choices}>
        {shown.map((path) => (
          <li key={path}>
            <Button variant="ghost" icon={FileText} onClick={() => open(path)}>
              {path}
            </Button>
          </li>
        ))}
      </ul>
    </Dialog>
  );
}
