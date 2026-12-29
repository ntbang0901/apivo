import {
  FlaskConical,
  Folder,
  FolderInput,
  GitBranch,
  GraduationCap,
  type LucideIcon,
  ServerCog,
} from 'lucide-react';
import type { Template } from '@/engine/api';
import { t } from '@/i18n';
import { moveInRadios } from '@/ui/radios';
import styles from './CreateWorkspace.module.css';

export type Source = 'empty' | 'import' | Template | 'git';

const SOURCES: { value: Source; icon: LucideIcon; name: () => string; about: () => string }[] = [
  {
    value: 'empty',
    icon: Folder,
    name: () => t('Empty'),
    about: () => t('Start from scratch, with nothing inside.'),
  },
  {
    value: 'import',
    icon: FolderInput,
    name: () => t('Another app'),
    about: () =>
      t('Once created, goes straight to bringing data from your old app into this workspace.'),
  },
  {
    value: 'project',
    icon: ServerCog,
    name: () => t('API project'),
    about: () =>
      t(
        'Dev, Staging and Production environments with a set of sample requests. Change the addresses to your own servers.',
      ),
  },
  {
    value: 'testing',
    icon: FlaskConical,
    name: () => t('Testing'),
    about: () =>
      t(
        'Requests with ready-made tests and a CSV data file. Sends to jsonplaceholder.typicode.com.',
      ),
  },
  {
    value: 'playground',
    icon: GraduationCap,
    name: () => t('Playground'),
    about: () =>
      t(
        'Seven short lessons you can send right away, no key needed. Sends to jsonplaceholder.typicode.com, dummyjson.com and api.open-meteo.com.',
      ),
  },
  {
    value: 'git',
    icon: GitBranch,
    name: () => t('From Git'),
    about: () => t('Clone a repository with the Git and Git account already on this machine.'),
  },
];

interface SourcesProps {
  value: Source;
  disabled: boolean;
  onChange: (source: Source) => void;
}

export function Sources({ value, disabled, onChange }: SourcesProps) {
  return (
    <div className={styles.sources}>
      <div
        role="radiogroup"
        aria-label={t('Start from')}
        className={styles.row}
        onKeyDown={moveInRadios}
      >
        {SOURCES.map(({ value: own, icon: Icon, name }) => (
          // biome-ignore lint/a11y/useSemanticElements: an option with an image cannot be drawn with a radio input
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
      <p className={styles.about}>{SOURCES.find((source) => source.value === value)?.about()}</p>
    </div>
  );
}
