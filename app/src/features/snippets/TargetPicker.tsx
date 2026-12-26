import { useMemo } from 'react';
import type { SnippetTarget } from '@/engine/api';
import { t } from '@/i18n';
import { type OptionGroup, SearchSelect } from '@/ui/SearchSelect';
import styles from './SnippetView.module.css';

interface Props {
  targets: SnippetTarget[];
  value: string;
  onChange: (id: string) => void;
}

/** Chọn ngôn ngữ và thư viện. */
export function TargetPicker({ targets, value, onChange }: Props) {
  const groups = useMemo(() => byLanguage(targets), [targets]);
  const current = targets.find(({ id }) => id === value);
  return (
    <SearchSelect
      label={t('Ngôn ngữ của mã')}
      search={t('Tìm ngôn ngữ hoặc thư viện')}
      nothing={t('Không có ngôn ngữ này')}
      value={value}
      groups={groups}
      onChange={onChange}
      display={
        current && (
          <>
            <span className={styles.language}>{current.language}</span> {current.library}
          </>
        )
      }
      className={styles.target}
    />
  );
}

/** Phần ruột đã xếp các đích cùng ngôn ngữ cạnh nhau. */
function byLanguage(targets: SnippetTarget[]): OptionGroup<string>[] {
  const groups = new Map<string, OptionGroup<string>>();
  for (const { id, language, library } of targets) {
    const group = groups.get(language) ?? { label: language, options: [] };
    group.options.push({ value: id, label: library, keywords: id });
    groups.set(language, group);
  }
  return [...groups.values()];
}
