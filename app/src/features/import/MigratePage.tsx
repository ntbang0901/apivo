import { File, FolderOpen } from 'lucide-react';
import type { ReactNode } from 'react';
import type { OtherApp } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import { FindHere } from './FindHere';
import { pickFiles, pickFolder } from './InputStep';
import styles from './MigratePage.module.css';
import { Problem } from './Problem';
import { Reading } from './Reading';
import { useImport } from './state';

interface App {
  name: string;
  /** Lấy dữ liệu ra khỏi app đó thế nào. */
  steps: () => ReactNode[];
  /** App đó lưu thẳng ra thư mục. `both` là file hay thư mục đều có. */
  folder?: 'only' | 'both';
  /** Tên định dạng, khi tên app không chứa nó. */
  format?: string;
  /** App cất dữ liệu ở chỗ mà phần ruột biết. */
  here?: OtherApp;
}

const APPS: App[] = [
  {
    name: 'Postman',
    steps: () => [
      t(
        'Lấy hết: vào Settings, Account settings, Account, bấm Export Data rồi Request Data Export. Postman gửi email có link tải file ZIP, link dùng được 2 ngày.',
      ),
      t(
        'Lấy một collection: mở menu ba chấm của nó, chọn More, Export collection. Môi trường cũng có Export trong menu ba chấm.',
      ),
      t('Tài khoản nhóm thì chỉ người quản trị mới xuất được tất cả dữ liệu.'),
    ],
  },
  {
    name: 'Insomnia',
    steps: () => [
      t('Mở Preferences, mục Data, bấm Export all data rồi chọn định dạng Insomnia v5.'),
      t('Chỉ cần một collection thì dùng Export trong menu của collection đó.'),
    ],
    here: 'insomnia',
  },
  {
    name: 'Hoppscotch',
    steps: () => [
      t('Ở khung Collections, bấm Import / Export rồi chọn Export as JSON.'),
      t('Môi trường xuất riêng, cũng bằng nút Import / Export ở khung Environments.'),
    ],
  },
  {
    name: 'Thunder Client',
    steps: () => [
      t(
        'Mở menu của từng collection, chọn Export. File nhận được có tên bắt đầu bằng thunder-collection.',
      ),
      t('Làm tương tự với từng môi trường ở mục Env.'),
      t('Collection lưu trong dự án thì kéo thư mục thunder-tests vào cửa sổ này.'),
    ],
    here: 'thunderClient',
  },
  {
    name: 'Bruno',
    steps: () => [
      t('Bruno đã lưu mỗi collection thành một thư mục. Chọn thẳng thư mục đó, không cần xuất.'),
      t('Giá trị của biến bí mật không nằm trong thư mục, nên phải nhập lại sau.'),
    ],
    folder: 'only',
    here: 'bruno',
  },
  {
    name: 'JetBrains HTTP Client, REST Client',
    format: '.http',
    steps: () => [
      t(
        'Chọn thư mục chứa các file .http hoặc .rest trong dự án, kể cả http-client.env.json. Không cần xuất.',
      ),
    ],
    folder: 'only',
  },
  {
    name: 'SoapUI',
    steps: () => [
      t('SoapUI và ReadyAPI lưu mỗi project thành một file .xml. Chọn thẳng file đó.'),
      t('Project lưu dạng thư mục (composite) thì chọn cả thư mục.'),
    ],
    folder: 'both',
  },
  {
    name: 'JMeter',
    steps: () => [
      t('Chọn file .jmx của test plan.'),
      t('File dữ liệu mà CSV Data Set đọc thì để cạnh file .jmx để app mang theo.'),
    ],
  },
];

/** Hướng dẫn mang dữ liệu từ app khác sang. Chỉ kể những app mà s1post đọc được file. */
export function MigratePage() {
  const { formats, reading, problem } = useImport();
  const apps = APPS.filter((app) =>
    formats.some((format) => format.name.includes(app.format ?? app.name)),
  );
  if (!apps.length) return <EmptyState title={t('Chưa tải được danh sách app')} />;
  return (
    <>
      <p className={styles.about}>
        {t(
          'Xuất dữ liệu ra file ở app cũ, rồi chọn file đó. Bạn được xem trước, chưa có gì bị ghi.',
        )}
      </p>
      {reading && <Reading />}
      {problem && <Problem problem={problem} />}
      {apps.map(({ name, steps, folder, here }) => (
        <section key={name} aria-label={name} className={styles.app}>
          <h3 className={styles.name}>{name}</h3>
          <ul className={styles.steps}>
            {steps().map((step, index) => (
              <li key={index}>{step}</li>
            ))}
          </ul>
          <div className={styles.buttons}>
            {folder !== 'only' && (
              <Button
                size="sm"
                icon={File}
                aria-label={t('Chọn file của {name}', { name })}
                onClick={() => void pickFiles()}
              >
                {t('Chọn file')}
              </Button>
            )}
            {folder && (
              <Button
                size="sm"
                icon={FolderOpen}
                aria-label={t('Chọn thư mục của {name}', { name })}
                onClick={() => void pickFolder()}
              >
                {t('Chọn thư mục')}
              </Button>
            )}
          </div>
          {here && <FindHere app={here} name={name} />}
        </section>
      ))}
    </>
  );
}
