import type { ReactNode } from 'react';
import type { ParentLevel } from '@/engine/api';
import { authName } from '@/features/parts/authKinds';
import { fieldOf } from '@/features/parts/SettingsEditor';
import { SETTING_GROUPS } from '@/features/parts/sendSettings';
import { t } from '@/i18n';
import { useDoc } from '@/state/docs';
import { equal } from '@/state/equal';
import { inheritedAuth, inheritedHeaders, useLevels } from '@/state/inherited';
import { showSection } from '@/state/sections';
import { openItem } from '@/state/tabs';
import { namedOr } from '@/ui/ItemName';
import { Group } from './InfoPanel';
import styles from './InfoPanel.module.css';

type Section = 'auth' | 'headers' | 'scripts' | 'settings';

const isSet = (value: unknown) => value !== null && !equal(value, []);

/** Request này gửi đi kèm những gì mà chính nó không ghi, và phải sửa ở đâu. */
export function Received({ id }: { id: string }) {
  const doc = useDoc(id);
  const levels = useLevels(id);
  if (!doc || !('auth' in doc) || levels.length === 0) return null;

  const auth = doc.auth ? null : inheritedAuth(levels);
  // Header cấp trên đi cùng lời gọi gRPC dưới dạng metadata.
  const own = 'headers' in doc ? doc.headers : 'metadata' in doc ? doc.metadata : [];
  const headers = inheritedHeaders(levels, own);
  // Script của cấp ngoài cùng chạy trước.
  // Mục không nhận response thì chỉ có script chạy trước.
  const hasResponse = doc.kind === 'request' || doc.kind === 'folder';
  const scripts = levels
    .map((from) => ({
      from,
      before: from.scripts.beforeRequest.trim(),
      after: hasResponse && from.scripts.afterResponse.trim(),
    }))
    .filter(({ before, after }) => before || after)
    .toReversed();
  const settings = SETTING_GROUPS.flatMap(({ rows }) => rows).flatMap((row) => {
    const field = fieldOf(row);
    const from = levels.find((level) => isSet(level.settings[field]));
    return from && !isSet(doc.settings[field]) ? [{ title: row.title(), from }] : [];
  });

  if (!auth && !headers.length && !scripts.length && !settings.length) {
    return (
      <Group title={t('Inherited')}>
        <p className={styles.note}>
          {t('Inherits nothing from the collection or folders around it.')}
        </p>
      </Group>
    );
  }
  return (
    <Group title={t('Inherited')}>
      <ul className={styles.received}>
        {auth && (
          <Line section="auth" from={auth.from} what={t('Authorization')}>
            {authName(auth.value)}
          </Line>
        )}
        {headers.map(({ value, from }) => (
          <Line key={`${from.id} ${value.name}`} section="headers" from={from} what="Header">
            <span className="mono">{value.name}</span>
          </Line>
        ))}
        {scripts.map(({ from, before, after }) => (
          <Line key={from.id} section="scripts" from={from} what="Script">
            {[before && t('pre-request'), after && t('post-response')].filter(Boolean).join(', ')}
          </Line>
        ))}
        {settings.map(({ title, from }) => (
          <Line key={title} section="settings" from={from} what={t('Settings')}>
            {title}
          </Line>
        ))}
      </ul>
    </Group>
  );
}

interface LineProps {
  section: Section;
  what: string;
  from: ParentLevel;
  children: ReactNode;
}

function Line({ section, what, from, children }: LineProps) {
  const open = () => {
    showSection('group', from.id, section);
    openItem(from.id);
  };
  return (
    <li>
      <button type="button" className={styles.line} onClick={open}>
        <span className={styles.what}>{what}</span>
        <span className={styles.which}>{children}</span>
        <span className={styles.from}>{t('from {name}', { name: namedOr(from.name) })}</span>
      </button>
    </li>
  );
}
