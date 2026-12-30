import { ChevronDown, Settings2 } from 'lucide-react';
import { useState } from 'react';
import type { AgentConnectionView, Setting } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { showArea } from '@/shell/areas';
import { useSession } from '@/state/session';
import { openSettings } from '@/state/settingsPage';
import { IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { toastError } from '@/ui/toast';
import styles from './chat.module.css';
import { codeFolder, configure, useChat } from './store';

async function addFolder(): Promise<void> {
  const folder = await platform.pickFolder({ title: t('Which code should the agent read?') });
  if (folder) await configure({ folder });
}

/**
 * What the app lets this agent do here, the same levels as in settings. There is nothing to show before
 * the agent has connected and the user has answered for it once.
 */
function useAccess(agent: string): { entries: MenuEntry[]; read: () => void } {
  const workspace = useSession((state) => state.workspace?.id);
  const [connection, setConnection] = useState<AgentConnectionView | null>(null);
  const read = () => {
    void call('agent.connections')
      .then((all) => {
        const mine = all?.find((one) => one.workspace === workspace && one.name === agent);
        setConnection(mine ?? null);
      })
      .catch(() => {});
  };
  if (!connection || connection.name !== agent) return { entries: [], read };
  const choose = (access: string) => () =>
    void call('agent.setAccess', { workspace: connection.workspace, name: agent, access })
      .then(read)
      .catch((error) => toastError(t("Couldn't change that"), error));
  const level = (value: string, label: string): MenuEntry => ({
    label,
    checked: connection.access === value,
    onSelect: choose(value),
  });
  return {
    entries: [
      { heading: t('What {agent} may change', { agent }) },
      level('read', t('Read only')),
      level('ask', t('Ask before changes')),
      level('edit', t('Edit without asking')),
      '-',
    ],
    read,
  };
}

export function Options({ agent }: { agent: string }) {
  const view = useChat((state) => state.view);
  // What else the agent lets be chosen, which would not fit in the bar.
  const others = view?.state.alive
    ? view.state.settings.filter((one, at, all) => !isBeside(one, at, all))
    : [];
  const folder = view?.state.folder ?? (view ? '' : codeFolder());
  const access = useAccess(agent);
  return (
    <Menu
      onOpenChange={(open) => open && access.read()}
      items={[
        ...access.entries,
        ...others.map((one) => ({
          label: `${one.name}: ${currentOf(one)}`,
          items: choicesOf(one),
        })),
        others.length > 0 && '-',
        {
          label: folder ? t('Change code folder…') : t('Add code folder…'),
          onSelect: () => void addFolder(),
        },
        !!folder && {
          label: t('Remove code folder'),
          hint: folder,
          onSelect: () => void configure({ folder: '' }),
        },
        '-',
        { label: t('Agent activity'), onSelect: () => showArea('drawer', 'agent') },
        { label: t('Agent settings'), onSelect: () => openSettings('agents') },
      ]}
    >
      <IconButton label={t('Chat options')} icon={Settings2} size="sm" />
    </Menu>
  );
}

/** The model stays beside the field, and so does the mode, which decides what the agent asks about. */
const isBeside = (one: Setting, at: number, all: Setting[]): boolean =>
  one.category === 'mode' ||
  one.category === 'model' ||
  (at === 0 && !all.some((other) => other.category === 'model'));

const choicesOf = (setting: Setting): MenuEntry[] =>
  setting.choices.map((one) => ({
    label: one.name,
    checked: one.value === setting.current,
    onSelect: () => void configure({ setting: { id: setting.id, value: one.value } }),
  }));

/** How full the memory of the conversation is, in the room beside the buttons so nothing moves. */
export function Usage() {
  const usage = useChat((state) => state.view?.state.usage);
  if (!usage || usage.size <= 0) return null;
  const percent = Math.round((usage.used / usage.size) * 100);
  const words = t('Context {percent}% used', { percent });
  return (
    <span className={styles.usage} title={words}>
      <span className="sr-only">{words}</span>
      <span aria-hidden>{percent}%</span>
    </span>
  );
}

/** A name that gives way when the bar is narrow, and the sign that it opens a menu. */
function Chosen({ children }: { children: string }) {
  return (
    <>
      <span>{children}</span>
      <ChevronDown size={11} aria-hidden />
    </>
  );
}

const currentOf = (setting: Setting): string =>
  setting.choices.find((one) => one.value === setting.current)?.name ?? '';

export function Choices() {
  const state = useChat((chat) => chat.view?.state);
  if (!state?.alive) return null;
  const { modes, settings } = state;
  const mode = modes?.all.find((one) => one.id === modes.current);
  return (
    <>
      {settings.filter(isBeside).map((setting) => (
        <Menu key={setting.id} items={choicesOf(setting)}>
          <button
            type="button"
            className={styles.choose}
            aria-label={`${setting.name}: ${currentOf(setting)}`}
            title={setting.name}
          >
            <Chosen>{currentOf(setting) || setting.name}</Chosen>
          </button>
        </Menu>
      ))}
      {modes && mode && (
        <Menu
          items={modes.all.map((one) => ({
            label: one.name,
            checked: one.id === modes.current,
            onSelect: () => void configure({ mode: one.id }),
          }))}
        >
          <button
            type="button"
            className={styles.choose}
            aria-label={t('Mode: {name}', { name: mode.name })}
          >
            <Chosen>{mode.name}</Chosen>
          </button>
        </Menu>
      )}
    </>
  );
}
