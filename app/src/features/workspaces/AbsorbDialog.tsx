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

type Part = 'collections' | 'environments' | 'datasets' | 'history' | 'drafts';

interface Choice {
  id: Part;
  count: (contents: ScratchContents) => number;
  label: (count: number, contents: ScratchContents) => string;
}

const PARTS: Choice[] = [
  {
    id: 'collections',
    count: ({ collections, mocks }) => collections + mocks,
    label: (_, { collections: count, mocks }) =>
      mocks
        ? t('Collections ({count}) và mock ({mocks})', { count, mocks })
        : t('Collections ({count})', { count }),
  },
  {
    id: 'environments',
    count: ({ environments }) => environments,
    label: (count) => t('Môi trường ({count})', { count }),
  },
  {
    id: 'datasets',
    count: ({ datasets }) => datasets,
    label: (count) => t('Dataset ({count})', { count }),
  },
  {
    id: 'history',
    count: ({ sends }) => sends,
    label: (count) => t('Lịch sử gửi ({count})', { count }),
  },
  {
    id: 'drafts',
    count: ({ drafts }) => drafts,
    label: (count) => t('Nội dung chưa lưu và tab đang mở ({count})', { count }),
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
  const filled = PARTS.filter(({ count }) => contents !== null && count(contents) > 0);
  // Khu nháp chỉ có biến toàn cục, cookie hay mẫu header thì vẫn chuyển được, vì chúng luôn đi theo.
  const hasNone = filled.length > 0 && filled.every(({ id }) => off.includes(id));
  const submit = () => {
    close();
    void absorbScratch(path, {
      collections: moves('collections'),
      environments: moves('environments'),
      datasets: moves('datasets'),
      history: moves('history'),
      drafts: moves('drafts'),
    });
  };

  return (
    <Dialog
      title={t('Chuyển khu nháp sang workspace có sẵn')}
      description={t(
        'Biến toàn cục, cookie và mẫu header còn thiếu được thêm vào. Biến trùng tên thì giữ giá trị của workspace nhận.',
      )}
      size="md"
      submitLabel={t('Chuyển')}
      submitDisabled={!path || !contents || hasNone}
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
          {PARTS.map(({ id, count, label }) => (
            <Checkbox
              key={id}
              label={label(count(contents), contents)}
              checked={count(contents) > 0 && moves(id)}
              disabled={count(contents) === 0}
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
