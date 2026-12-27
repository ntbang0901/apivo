import { FolderOpen } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { ScratchContents } from '@/engine/api';
import { useOtherWorkspaces } from '@/features/parts/otherWorkspaces';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { loadScratch, useScratch } from '@/state/scratch';
import { lastPart } from '@/state/workspaces';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { Select } from '@/ui/Select';
import { Checkbox } from '@/ui/Toggle';
import { toastError } from '@/ui/toast';
import styles from './AbsorbDialog.module.css';
import { absorbScratch } from './scratch';

type Part = 'collections' | 'environments' | 'history' | 'drafts';

const PARTS: { id: Part; label: (contents: ScratchContents) => string }[] = [
  {
    id: 'collections',
    label: ({ collections }) => t('Collections ({count})', { count: collections }),
  },
  {
    id: 'environments',
    label: ({ environments }) => t('Môi trường ({count})', { count: environments }),
  },
  { id: 'history', label: ({ sends }) => t('Lịch sử gửi ({count})', { count: sends }) },
  {
    id: 'drafts',
    label: ({ drafts }) => t('Nội dung chưa lưu và tab đang mở ({count})', { count: drafts }),
  },
];

/** Chọn workspace nhận và những thứ trong khu nháp sẽ chuyển sang đó. */
export function AbsorbDialog({ close }: { close: () => void }) {
  const known = useOtherWorkspaces();
  const [picked, setPicked] = useState<string | null>(null);
  const [path, setPath] = useState(known[0]?.path ?? '');
  const [off, setOff] = useState<Part[]>([]);
  const contents = useScratch((state) => state.contents);
  useEffect(() => void loadScratch().catch((error) => toastError(t('Chưa đọc được'), error)), []);
  const options = known.map(({ name, path }) => ({ value: path, label: name, description: path }));
  if (picked && !known.some((one) => one.path === picked)) {
    options.push({ value: picked, label: lastPart(picked), description: picked });
  }
  const pick = async () => {
    const folder = await platform.pickFolder({ title: t('Chọn thư mục của workspace') });
    if (!folder) return;
    setPicked(folder);
    setPath(folder);
  };
  const moves = (part: Part) => !off.includes(part);
  const submit = () => {
    close();
    void absorbScratch(path, {
      collections: moves('collections'),
      environments: moves('environments'),
      history: moves('history'),
      drafts: moves('drafts'),
    });
  };

  return (
    <Dialog
      title={t('Chuyển khu nháp sang workspace có sẵn')}
      description={t(
        'Biến toàn cục và cookie còn thiếu được thêm vào. Trùng tên thì giữ giá trị của workspace nhận.',
      )}
      size="md"
      submitLabel={t('Chuyển')}
      submitDisabled={!path || !contents}
      onClose={close}
      onSubmit={submit}
    >
      <div className={styles.target}>
        <Select
          label={t('Workspace nhận')}
          className={styles.select ?? ''}
          value={path}
          options={options}
          onChange={setPath}
        />
        <Button icon={FolderOpen} onClick={() => void pick()}>
          {t('Chọn thư mục…')}
        </Button>
      </div>
      {contents && (
        <fieldset className={styles.parts}>
          <legend>{t('Những gì chuyển sang')}</legend>
          {PARTS.map(({ id, label }) => (
            <Checkbox
              key={id}
              label={label(contents)}
              checked={moves(id)}
              onChange={(on) =>
                setOff((old) => (on ? old.filter((one) => one !== id) : [...old, id]))
              }
            />
          ))}
        </fieldset>
      )}
    </Dialog>
  );
}
