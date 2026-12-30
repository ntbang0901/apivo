import { useState } from 'react';
import { t } from '@/i18n';
import { Select } from '@/ui/Select';
import styles from './server.module.css';
import { roleName } from './words';

/** Someone's role, changed on the spot. Shows the new one while the server is told. */
export function RoleSelect({
  name,
  role,
  roles,
  change,
}: {
  name: string;
  role: string;
  roles: string[];
  /** Settles once the list shows what the server made of it. */
  change: (role: string) => Promise<unknown>;
}) {
  const [next, setNext] = useState<string | null>(null);
  const shown = next ?? role;
  return (
    <Select
      size="sm"
      className={styles.role}
      label={t('Role of {name}', { name })}
      value={shown}
      options={roles.map((value) => ({ value, label: roleName(value) }))}
      display={roleName(shown)}
      onChange={async (chosen) => {
        if (next !== null || chosen === role) return;
        setNext(chosen);
        try {
          await change(chosen);
        } finally {
          setNext(null);
        }
      }}
    />
  );
}
