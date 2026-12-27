import type { MockMode } from '@/engine/api';
import { t } from '@/i18n';
import { Segmented, Switch } from '@/ui/Toggle';
import styles from '../NewMock.module.css';

export type Answers = 'examples' | MockMode;

/** Mock trả lời bằng ví dụ đã lưu, hay bằng code sinh ra từ nguồn. */
export function CodeChoice({
  value,
  sync,
  canSync,
  onChange,
  onSync,
}: {
  value: Answers;
  sync: boolean;
  /** Nguồn còn đọc lại được để sinh lại. */
  canSync: boolean;
  onChange: (value: Answers) => void;
  onSync: (sync: boolean) => void;
}) {
  const hints: Record<Answers, string> = {
    examples: t('Trả đúng ví dụ đã lưu, chỉnh trên màn hình, không cần viết gì.'),
    static: t('Mỗi địa chỉ một đoạn JavaScript trả một câu cố định, để bạn sửa tiếp.'),
    stateful: t('Tạo, sửa, xóa được và nhớ dữ liệu giữa các lần gọi, có kiểm dữ liệu gửi lên.'),
  };
  return (
    <>
      <div className={styles.field}>
        <span className={styles.label}>{t('Trả lời bằng')}</span>
        <Segmented
          label={t('Trả lời bằng')}
          value={value}
          options={[
            { value: 'examples', label: t('Ví dụ đã lưu§nhiều') },
            { value: 'static', label: t('Code đơn giản') },
            { value: 'stateful', label: t('Code có dữ liệu') },
          ]}
          onChange={onChange}
        />
      </div>
      <p className={styles.hint}>{hints[value]}</p>
      {value !== 'examples' && canSync && (
        <Switch
          label={t('Tự cập nhật khi nguồn đổi')}
          hint={t('Chỉ khi bạn chưa sửa code. Đã sửa thì app hỏi trước.')}
          checked={sync}
          onChange={onSync}
        />
      )}
    </>
  );
}
