import { formatNumber, t } from '@/i18n';
import { Banner, EmptyState } from '@/ui/Notice';
import { Spinner } from '@/ui/Spinner';
import { listed } from '../parts/titles';
import styles from './SearchView.module.css';
import { useSearch } from './state';

const MOST_NAMED = 3;

/** Những phần mà danh sách kết quả chưa nói tới. */
export function Notes() {
  const result = useSearch((state) => state.result);
  if (!result) return null;
  const shown = result.items.reduce((sum, { hits }) => sum + hits.length, 0);
  const hidden = result.total - shown;
  const { skipped, unread } = result;
  return (
    <>
      {hidden > 0 && (
        <Banner>
          {t(
            'Đang hiện {shown} chỗ đầu, còn {hidden} chỗ nữa. Gõ rõ hơn hoặc lọc bớt để thấy hết.',
            {
              shown: formatNumber(shown),
              hidden: formatNumber(hidden),
            },
          )}
        </Banner>
      )}
      {skipped.length > 0 && (
        <Banner kind="warn">
          {t(
            'Biểu thức này phải thử quá nhiều cách nên một phần của {names} chưa được tìm. Hãy viết biểu thức đơn giản hơn.',
            { names: listed(skipped, MOST_NAMED) },
          )}
        </Banner>
      )}
      {unread.length > 0 && (
        <Banner kind="warn">
          {t('File của {names} bị hỏng nên chưa được tìm. Mở ra từ cây để xem lỗi.', {
            names: listed(unread, MOST_NAMED),
          })}
        </Banner>
      )}
    </>
  );
}

export function Nothing() {
  const { wanted, result, busy, problem } = useSearch();
  if (busy) {
    return (
      <div className={styles.waiting}>
        <Spinner size={16} />
        {t('Đang tìm…')}
      </div>
    );
  }
  if (problem) return null;
  if (!wanted.text) {
    return (
      <p className={styles.hint}>
        {t(
          'Tìm trong tên, địa chỉ, header, body, script, tài liệu, biến và ví dụ. Giá trị của biến bí mật không được tìm, chữ trong ô bí mật không hiện ra.',
        )}
      </p>
    );
  }
  if (!result) return null;
  const isFiltered = Boolean(
    wanted.places.length || wanted.methods.length || wanted.tags.length || wanted.within,
  );
  return (
    <EmptyState title={t('Không tìm thấy gì khớp')}>
      {isFiltered && t('Đang lọc bớt chỗ tìm. Bỏ lọc để tìm trong cả workspace.')}
    </EmptyState>
  );
}
