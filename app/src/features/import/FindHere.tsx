import { Search } from 'lucide-react';
import { useState } from 'react';
import type { FoundPlace, OtherApp } from '@/engine/api';
import { call } from '@/engine/client';
import { momentOf, useToday } from '@/features/parts/days';
import { useLoaded, useRefreshed } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { Spinner } from '@/ui/Spinner';
import styles from './FindHere.module.css';
import { together } from './folders';
import { addSources } from './state';

const WHERE: Record<OtherApp, () => string> = {
  insomnia: () => t('Chỉ đọc khi bạn bấm, và chỉ đọc trong:'),
  thunderClient: () =>
    t(
      'Chỉ đọc khi bạn bấm: cài đặt của VS Code để biết bạn có đổi chỗ lưu không, rồi các thư mục dưới đây.',
    ),
  bruno: () => t('Chỉ đọc khi bạn bấm: thư mục dưới đây, rồi các thư mục collection Bruno đã mở.'),
};

/** Tìm dữ liệu app khác đang cất trên máy. Chỉ đọc khi người dùng bấm, và nói trước sẽ đọc đâu. */
export function FindHere({ app, name }: { app: OtherApp; name: string }) {
  const [round, setRound] = useState(0);
  const where = useLoaded(app, () => call('import.find', { app, look: false }));
  const found = useRefreshed(round ? `${app} ${round}` : null, () =>
    call('import.find', { app, look: true }),
  );
  return (
    <div className={styles.find}>
      <Button
        size="sm"
        icon={Search}
        aria-label={t('Tìm trên máy này: {name}', { name })}
        onClick={() => setRound(round + 1)}
      >
        {t('Tìm trên máy này')}
      </Button>
      <p className={styles.where}>{WHERE[app]()}</p>
      <ul className={styles.folders}>
        {together(where.value?.searched ?? []).map((folder) => (
          <li key={folder}>
            <code>{folder}</code>
          </li>
        ))}
      </ul>
      {found.isSlow && (
        <div className={styles.wait} role="status">
          <Spinner instant />
          {t('Đang tìm…')}
        </div>
      )}
      {found.problem && <Banner kind="error">{found.problem}</Banner>}
      {found.value &&
        (found.value.places.length ? (
          <ul className={styles.places}>
            {found.value.places.map((place) => (
              <Place key={place.path} place={place} />
            ))}
          </ul>
        ) : (
          <Banner>{t('Không thấy dữ liệu của {name} ở những thư mục trên.', { name })}</Banner>
        ))}
    </div>
  );
}

function Place({ place }: { place: FoundPlace }) {
  const now = useToday();
  const { path, shown, requests, modified } = place;
  const facts = [
    requests === null ? null : t('{count} request', { count: requests }),
    modified === null ? null : t('Sửa lúc {when}', { when: momentOf(modified, now) }),
  ];
  return (
    <li className={styles.place}>
      <span className={styles.path}>{shown}</span>
      <span className={styles.facts}>{facts.filter(Boolean).join(' · ')}</span>
      <Button
        size="sm"
        aria-label={t('Xem trước {path}', { path: shown })}
        onClick={() => void addSources([{ type: 'path', path }])}
      >
        {t('Xem trước')}
      </Button>
    </li>
  );
}
