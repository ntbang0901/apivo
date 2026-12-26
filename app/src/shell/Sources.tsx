import {
  FlaskConical,
  Folder,
  GitBranch,
  GraduationCap,
  type LucideIcon,
  ServerCog,
} from 'lucide-react';
import { useRef } from 'react';
import type { Template } from '@/engine/api';
import { t } from '@/i18n';
import styles from './CreateWorkspace.module.css';

export type Source = 'empty' | Template | 'git';

const SOURCES: { value: Source; icon: LucideIcon; name: () => string; about: () => string }[] = [
  {
    value: 'empty',
    icon: Folder,
    name: () => t('Trống'),
    about: () => t('Bắt đầu từ đầu, chưa có gì bên trong.'),
  },
  {
    value: 'project',
    icon: ServerCog,
    name: () => t('Dự án API'),
    about: () =>
      t(
        'Ba môi trường Dev, Staging, Production và một bộ request mẫu. Sửa địa chỉ thành server của bạn.',
      ),
  },
  {
    value: 'testing',
    icon: FlaskConical,
    name: () => t('Kiểm thử'),
    about: () =>
      t('Request có sẵn kiểm tra và một file dữ liệu CSV. Gửi tới jsonplaceholder.typicode.com.'),
  },
  {
    value: 'playground',
    icon: GraduationCap,
    name: () => t('Học thử'),
    about: () =>
      t(
        'Bảy bài ngắn, gửi được ngay, không cần khóa. Gửi tới jsonplaceholder.typicode.com, dummyjson.com và api.open-meteo.com.',
      ),
  },
  {
    value: 'git',
    icon: GitBranch,
    name: () => t('Từ Git'),
    about: () => t('Lấy một repo về bằng Git và tài khoản Git có sẵn trên máy này.'),
  },
];

interface SourcesProps {
  value: Source;
  disabled: boolean;
  onChange: (source: Source) => void;
}

export function Sources({ value, disabled, onChange }: SourcesProps) {
  const row = useRef<HTMLDivElement>(null);
  const current = SOURCES.findIndex((source) => source.value === value);
  const move = (step: number) => {
    const next = (current + step + SOURCES.length) % SOURCES.length;
    const source = SOURCES[next];
    if (!source) return;
    onChange(source.value);
    row.current?.querySelectorAll('button')[next]?.focus();
  };
  return (
    <div className={styles.sources}>
      <div
        ref={row}
        role="radiogroup"
        aria-label={t('Bắt đầu từ')}
        className={styles.row}
        onKeyDown={(event) => {
          const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
          if (!step) return;
          event.preventDefault();
          move(step);
        }}
      >
        {SOURCES.map(({ value: own, icon: Icon, name }) => (
          // biome-ignore lint/a11y/useSemanticElements: ô chọn có hình không vẽ được bằng input radio
          <button
            key={own}
            type="button"
            role="radio"
            aria-checked={own === value}
            tabIndex={own === value ? 0 : -1}
            disabled={disabled}
            className={styles.source}
            onClick={() => onChange(own)}
          >
            <Icon size={20} strokeWidth={1.6} aria-hidden />
            {name()}
          </button>
        ))}
      </div>
      <p className={styles.about}>{SOURCES[current]?.about()}</p>
    </div>
  );
}
