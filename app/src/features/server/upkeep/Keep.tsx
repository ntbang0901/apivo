import { use, useState } from 'react';
import type { ServerSettings, SettingFrom, WouldForget } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { useHeld } from '@/state/held';
import { Button } from '@/ui/Button';
import { confirm } from '@/ui/dialogs';
import { NumberField } from '@/ui/TextField';
import { toast } from '@/ui/toast';
import { guarded } from '../confirm';
import { Outcome } from '../Outcome';
import { Answer } from '../Parts';
import { type Loaded, SignedAs } from '../remote';
import styles from '../server.module.css';
import own from './upkeep.module.css';

const FIELDS = [
  { name: 'history', label: () => t('Earlier versions and deleted items') },
  { name: 'audit', label: () => t('Audit log') },
  { name: 'sessionIdle', label: () => t('Sign out when unused for') },
  { name: 'sessionMax', label: () => t('Always sign out after') },
] as const;

type Name = (typeof FIELDS)[number]['name'];

const fromWords = (from: SettingFrom) =>
  from === 'app' ? t('Changed here') : from === 'file' ? t('From server.yaml') : t('Default');

/** What the next cleanup removes, or that nothing is that old yet. */
function forgotten({ versions, items, workspaces }: WouldForget) {
  const parts = [
    versions > 0 && t('{count} earlier {count:version|versions}', { count: versions }),
    items > 0 && t('{count} deleted {count:item|items}', { count: items }),
    workspaces > 0 && t('{count} deleted {count:workspace|workspaces}', { count: workspaces }),
  ].filter((part) => part !== false);
  return parts.length === 0
    ? t('Nothing is that old yet.')
    : t('Right now that is {list}.', { list: parts.join(', ') });
}

export function Keep({ server, settings }: { server: string; settings: Loaded<ServerSettings> }) {
  return (
    <section className={styles.section} aria-label={t('How long things are kept')}>
      <h3 className={styles.subtitle}>{t('How long things are kept')}</h3>
      <Answer from={settings}>
        {(found) => <Days server={server} found={found} saved={settings.reload} />}
      </Answer>
    </section>
  );
}

function Days({
  server,
  found,
  saved,
}: {
  server: string;
  found: ServerSettings;
  saved: () => Promise<void>;
}) {
  /** Only what was typed, so an answer coming in changes the fields nobody touched. */
  const [typed, setTyped] = useHeld<Partial<Record<Name, number | null>>>(
    `days ${server}`,
    {},
    use(SignedAs),
  );
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const type = (name: Name, value: number | null) => {
    setFailure(null);
    setTyped((old) => ({ ...old, [name]: value }));
  };
  const drop = (name: Name) =>
    setTyped((old) => Object.fromEntries(Object.entries(old).filter(([key]) => key !== name)));
  const daysOf = (name: Name) => {
    const own = typed[name];
    return own === undefined ? found[name].days : own;
  };
  const changes: Partial<Record<Name, number>> = {};
  for (const { name } of FIELDS) {
    const value = daysOf(name);
    if (value !== null && value !== found[name].days) changes[name] = value;
  }

  const isChanged = Object.keys(changes).length > 0;
  const idle = daysOf('sessionIdle');
  const longest = daysOf('sessionMax');
  // The server refuses it too, but only after the click and without saying which number.
  const isTooShort = idle !== null && longest !== null && longest < idle;
  const canSave = isChanged && !isTooShort;

  /** What is removed for good is said first. */
  const agreed = async () => {
    const lost: string[] = [];
    if (changes.history !== undefined && changes.history < found.history.days) {
      const asked = await guarded(server, () =>
        call('remote.setUpkeepSettings', { server, ...changes, dryRun: true }),
      );
      if (!asked) return false;
      const count = changes.history;
      lost.push(
        t('Earlier versions and deleted items older than {count} {count:day|days} are removed.', {
          count,
        }),
      );
      if (asked.value.wouldForget) lost.push(forgotten(asked.value.wouldForget));
    }
    if (changes.audit !== undefined && changes.audit < found.audit.days) {
      const count = changes.audit;
      lost.push(t('Audit lines older than {count} {count:day is|days are} removed.', { count }));
    }
    if (lost.length === 0) return true;
    return confirm({
      title: t('Keep them for a shorter time?'),
      message: `${lost.join(' ')} ${t("This happens at the next cleanup and can't be undone.")}`,
      confirmLabel: t('Shorten'),
      danger: true,
    });
  };

  const save = async () => {
    if (busy || !canSave) return;
    setBusy(true);
    setFailure(null);
    try {
      if (await agreed()) {
        const done = await guarded(server, () =>
          call('remote.setUpkeepSettings', { server, ...changes }),
        );
        if (done) {
          toast(t('Saved'), { kind: 'ok' });
          await saved();
          // What was typed while the server answered is not saved yet.
          setTyped((old) =>
            Object.fromEntries(
              Object.entries(old).filter(([key, value]) => value !== changes[key as Name]),
            ),
          );
        }
      }
    } catch (error) {
      setFailure(errorMessage(error));
    }
    setBusy(false);
  };

  return (
    <form
      className={styles.form}
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <div className={own.days}>
        {FIELDS.map(({ name, label }) => (
          <NumberField
            key={name}
            label={label()}
            hint={fromWords(found[name].from)}
            error={
              name === 'sessionMax' && isTooShort
                ? t('Must be at least {count}', { count: idle })
                : null
            }
            unit={daysOf(name) === 1 ? t('day') : t('days')}
            min={1}
            max={3650}
            value={daysOf(name)}
            onChange={(value) => type(name, value)}
            onDone={() => daysOf(name) === null && drop(name)}
            onCancel={() => drop(name)}
          />
        ))}
      </div>
      <div className={styles.actions}>
        {/* `disabled` would drop the keyboard on the page once the save has gone through. */}
        <Button type="submit" busy={busy} aria-disabled={busy || !canSave || undefined}>
          {t('Save')}
        </Button>
      </div>
      <Outcome failure={failure} />
    </form>
  );
}
