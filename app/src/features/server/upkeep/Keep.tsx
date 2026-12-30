import { useState } from 'react';
import type { ServerSettings, SettingFrom, WouldForget } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { confirm } from '@/ui/dialogs';
import { NumberField } from '@/ui/TextField';
import { Switch } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import { act, guarded } from '../confirm';
import { Outcome } from '../Outcome';
import { Answer } from '../Parts';
import { useRemote } from '../remote';
import styles from '../server.module.css';
import own from './upkeep.module.css';

const FIELDS = [
  { name: 'history', label: () => t('Earlier versions and deleted items') },
  { name: 'audit', label: () => t('Audit log') },
  { name: 'sessionIdle', label: () => t('Sign-in left unused') },
  { name: 'sessionMax', label: () => t('Sign-in at most') },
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

export function Keep({
  server,
  remind,
  changed,
}: {
  server: string;
  remind: boolean;
  changed: () => Promise<void>;
}) {
  const settings = useRemote(`${server}/upkeepSettings`, () =>
    call('remote.upkeepSettings', { server }),
  );
  const [busy, setBusy] = useState(false);
  const toggle = async (wanted: boolean) => {
    setBusy(true);
    await act(server, t("Couldn't change the reminder"), () =>
      call('remote.setUpkeepSettings', { server, remind: wanted }),
    );
    await changed();
    setBusy(false);
  };
  return (
    <section className={styles.section} aria-label={t('How long things are kept')}>
      <h3 className={styles.subtitle}>{t('How long things are kept')}</h3>
      <Answer from={settings}>
        {(found) => (
          // Saved values start the form over.
          <Days key={JSON.stringify(found)} server={server} found={found} saved={settings.reload} />
        )}
      </Answer>
      <Switch
        label={t('Remind me when no backup leaves the server for a week')}
        checked={remind}
        disabled={busy}
        onChange={(wanted) => void toggle(wanted)}
      />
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
  const [days, setDays] = useState<Record<Name, number | null>>({
    history: found.history.days,
    audit: found.audit.days,
    sessionIdle: found.sessionIdle.days,
    sessionMax: found.sessionMax.days,
  });
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const changes: Partial<Record<Name, number>> = {};
  for (const { name } of FIELDS) {
    const value = days[name];
    if (value !== null && value !== found[name].days) changes[name] = value;
  }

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
            unit={t('days')}
            min={1}
            max={3650}
            value={days[name]}
            onChange={(value) => setDays((old) => ({ ...old, [name]: value }))}
          />
        ))}
      </div>
      <div className={styles.actions}>
        <Button type="submit" busy={busy} disabled={Object.keys(changes).length === 0}>
          {t('Save')}
        </Button>
      </div>
      <Outcome failure={failure} />
    </form>
  );
}
