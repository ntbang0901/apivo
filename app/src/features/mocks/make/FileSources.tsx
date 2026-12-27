import { X } from 'lucide-react';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { Button, IconButton } from '@/ui/Button';
import { TextField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import styles from '../NewMock.module.css';

/** File CSV, JSON làm dữ liệu cho mock. */
export function RowsSource({
  paths,
  onChange,
}: {
  paths: string[];
  onChange: (paths: string[]) => void;
}) {
  const pick = async () => {
    const found = await platform.pickFiles({ title: t('Chọn file CSV hoặc JSON'), many: true });
    onChange([...new Set([...paths, ...found])]);
  };
  return (
    <>
      <p className={styles.hint}>
        {t(
          'Mỗi file thành một loại dữ liệu, liệt kê, thêm, sửa và xóa được. 20 dòng đầu là dữ liệu ban đầu.',
        )}
      </p>
      {paths.length > 0 && (
        <ul className={styles.files} aria-label={t('File đã chọn')}>
          {paths.map((path) => (
            <li key={path}>
              <span className="mono" title={path}>
                {path}
              </span>
              <IconButton
                label={t('Bỏ {name}', { name: path })}
                icon={X}
                size="sm"
                onClick={() => onChange(paths.filter((one) => one !== path))}
              />
            </li>
          ))}
        </ul>
      )}
      <Button size="sm" data-first-focus onClick={() => void pick()}>
        {t('Chọn file…')}
      </Button>
    </>
  );
}

export type CodeStart = 'blank' | 'postman';

/** Tự viết từ khung mẫu, hoặc mang thư mục mock đã có của Postman sang. */
export function CodeSource({
  start,
  folder,
  onStart,
  onFolder,
}: {
  start: CodeStart;
  folder: string;
  onStart: (start: CodeStart) => void;
  onFolder: (folder: string) => void;
}) {
  const pick = async () => {
    const found = await platform.pickFolder({ title: t('Chọn thư mục postman/mocks') });
    if (found) onFolder(found);
  };
  return (
    <>
      <Segmented
        label={t('Bắt đầu từ')}
        value={start}
        options={[
          { value: 'blank', label: t('Khung code trống') },
          { value: 'postman', label: t('Thư mục mock của Postman') },
        ]}
        onChange={onStart}
      />
      {start === 'blank' ? (
        <p className={styles.hint}>
          {t(
            'Một file JavaScript như server Node, có sẵn một địa chỉ để sửa. File nằm cạnh collection nên commit được.',
          )}
        </p>
      ) : (
        <>
          <div className={styles.folder}>
            <TextField
              label={t('Thư mục')}
              showLabel={false}
              data-first-focus
              mono
              placeholder="postman/mocks"
              value={folder}
              onChange={onFolder}
            />
            <Button size="sm" onClick={() => void pick()}>
              {t('Chọn thư mục…')}
            </Button>
          </div>
          <p className={styles.hint}>
            {t('Code và file dữ liệu được chép thành mock của app, thư mục gốc giữ nguyên.')}
          </p>
        </>
      )}
    </>
  );
}
