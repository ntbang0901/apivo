import { Ellipsis } from 'lucide-react';
import { useEffect, useState } from 'react';
import { call } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Menu } from '@/ui/Menu';
import { Tooltip } from '@/ui/Tooltip';
import type { Place } from '../text/TextPane';
import { valueMenu } from '../text/textMenu';
import type { Body } from '../useBody';
import { jsonPath } from './path';
import styles from './value.module.css';

interface Props {
  id: string;
  body: Body;
  /** Chỗ con trỏ đang đứng, nếu ở đó có giá trị JSON. */
  place: Place | null;
  lines: number | null;
}

/** Giữ phím mũi tên thì chỉ hỏi chỗ dừng lại. */
const MOVING = 60;

/** Chân khung: đường dẫn của giá trị đang đứng, và số dòng. */
export function ValueFoot({ id, body, place, lines }: Props) {
  const [path, setPath] = useState<string | null>(null);
  const { view } = body.wanted;
  useEffect(() => {
    if (!place) return;
    let stale = false;
    const timer = setTimeout(() => {
      call('response.at', { view, ...place }).then(
        (found) => !stale && setPath(found?.path ? jsonPath(found.path) : null),
        () => !stale && setPath(null),
      );
    }, MOVING);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [view, place]);
  return (
    <div className={styles.foot}>
      {path && place && (
        <>
          <Tooltip content={t('Chép đường dẫn')}>
            <button
              type="button"
              aria-label={t('Đường dẫn {path}', { path })}
              className={styles.path}
              onClick={() => void copyText(path)}
            >
              {path}
            </button>
          </Tooltip>
          <Menu side="top" items={() => valueMenu(id, body, place)}>
            <IconButton label={t('Làm gì với giá trị này')} icon={Ellipsis} size="sm" />
          </Menu>
        </>
      )}
      {lines !== null && (
        <span className={styles.size}>{t('Dài {count} dòng', { count: formatNumber(lines) })}</span>
      )}
    </div>
  );
}
