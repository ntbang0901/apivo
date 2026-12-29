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

/** Choose language and library. */
export function TargetPicker({ targets, value, onChange }: Props) {
  const groups = useMemo(() => byLanguage(targets), [targets]);
  const current = targets.find(({ id }) => id === value);
  return (
    <SearchSelect
      label={t('Code language')}
      search={t('Find a language or library')}
      nothing={t('No such language')}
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

/** The engine already lists targets of one language next to each other. */
function byLanguage(targets: SnippetTarget[]): OptionGroup<string>[] {
  const groups = new Map<string, OptionGroup<string>>();
  for (const { id, language, library } of targets) {
    const group = groups.get(language) ?? { label: language, options: [] };
    group.options.push({ value: id, label: library, keywords: id });
    groups.set(language, group);
  }
  return [...groups.values()];
}
