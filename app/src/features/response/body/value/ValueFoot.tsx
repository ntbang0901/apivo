import { Ellipsis } from 'lucide-react';
import { useEffect, useState } from 'react';
import { call } from '@/engine/client';
import { jsonPath } from '@/features/parts/jsonPath';
import { formatNumber, t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { Tooltip } from '@/ui/Tooltip';
import type { Place } from '../text/TextPane';
import type { Body } from '../useBody';
import styles from './value.module.css';

interface Props {
  body: Body;
  /** Chỗ con trỏ đang đứng, nếu giá trị ở đó có đường dẫn. */
  place: Place | null;
  /** Những việc làm được ở chỗ con trỏ, cho người không dùng chuột. */
  menu: (() => MenuEntry[]) | null;
  lines: number | null;
}

/** Giữ phím mũi tên thì chỉ hỏi chỗ dừng lại. */
const MOVING = 60;

/** Chân khung: đường dẫn của giá trị đang đứng, và số dòng. */
export function ValueFoot({ body, place, menu, lines }: Props) {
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
      {/* Đường dẫn tới sau một nhịp, đứng trước thì nó đẩy nút đi đúng lúc đang bấm. */}
      {menu && (
        <Menu side="top" items={menu}>
          <IconButton label={t('Làm gì với chỗ này')} icon={Ellipsis} size="sm" />
        </Menu>
      )}
      {path && place && (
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
      )}
      {lines !== null && (
        <span className={styles.size}>{t('Dài {count} dòng', { count: formatNumber(lines) })}</span>
      )}
    </div>
  );
}
