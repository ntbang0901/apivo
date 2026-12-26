import clsx from 'clsx';
import { CaseSensitive, ChevronDown, ChevronUp, Regex, WholeWord, X } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { formatNumber, t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import styles from '../bars.module.css';
import type { Query } from './find';
import type { Finding } from './useFind';

interface Props {
  query: Query;
  finding: Finding;
  /** Đổi giá trị là nhận con trỏ. */
  calls: number;
  onChange: (query: Query) => void;
  onClose: () => void;
}

export function FindBar({ query, finding, calls, onChange, onClose }: Props) {
  const input = useRef<HTMLInputElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `calls` đổi là người dùng vừa gọi ô này
  useEffect(() => input.current?.select(), [calls]);
  const { found, current, problem, go } = finding;
  const count = found?.starts.length ?? 0;
  const total = `${formatNumber(count)}${found?.more ? '+' : ''}`;
  const status = found && (count ? `${formatNumber(current + 1)}/${total}` : t('Không thấy'));
  const flip = (key: 'matchCase' | 'wholeWord' | 'regexp') =>
    onChange({ ...query, [key]: !query[key] });
  return (
    <search className={styles.bar} aria-label={t('Tìm trong body')}>
      <div className={clsx(styles.box, problem && styles.wrong)}>
        <input
          ref={input}
          aria-label={t('Chữ cần tìm')}
          placeholder={t('Tìm trong body')}
          value={query.text}
          aria-invalid={problem ? true : undefined}
          autoComplete="off"
          autoCorrect="off"
          autoCapitalize="off"
          spellCheck={false}
          onChange={(event) => onChange({ ...query, text: event.target.value })}
          onKeyDown={(event) => {
            if (event.nativeEvent.isComposing) return;
            if (event.key === 'Enter') go(event.shiftKey ? -1 : 1);
            else if (event.key === 'Escape') onClose();
            else return;
            event.preventDefault();
          }}
        />
        <IconButton
          label={t('Phân biệt hoa thường')}
          icon={CaseSensitive}
          size="sm"
          active={query.matchCase}
          onClick={() => flip('matchCase')}
        />
        <IconButton
          label={t('Cả từ')}
          icon={WholeWord}
          size="sm"
          active={query.wholeWord}
          onClick={() => flip('wholeWord')}
        />
        <IconButton
          label={t('Biểu thức chính quy')}
          icon={Regex}
          size="sm"
          active={query.regexp}
          onClick={() => flip('regexp')}
        />
      </div>
      <span role="status" className={clsx(styles.status, problem && styles.error)}>
        {problem ?? status}
      </span>
      <IconButton
        label={t('Kết quả trước')}
        icon={ChevronUp}
        size="sm"
        disabled={!count}
        onClick={() => go(-1)}
      />
      <IconButton
        label={t('Kết quả tiếp theo')}
        icon={ChevronDown}
        size="sm"
        disabled={!count}
        onClick={() => go(1)}
      />
      <IconButton label={t('Đóng ô tìm')} icon={X} size="sm" onClick={onClose} />
    </search>
  );
}
