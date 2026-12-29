import { FileCode2, Save } from 'lucide-react';
import { useEffect, useState } from 'react';
import { create } from 'zustand';
import { CodeEditor } from '@/editor/CodeEditor';
import { call, errorMessage, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { useShortcut } from '@/shell/shortcuts';
import { keepApart } from '@/state/apart';
import { forgetClosed } from '@/state/closedTabs';
import { onEngine } from '@/state/events';
import { recall, remember } from '@/state/memory';
import { allTabs, openTab, removeTab, type TabData } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { confirm } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { toast } from '@/ui/toast';
import { useSaveKeys } from './saveKeys';
import styles from './yaml.module.css';

export const TEXT_TAB = 'datasetText';

export const openYaml = (id: string) => openTab({ type: TEXT_TAB, id });

interface Typed {
  text: string;
  saved: string;
  revision: string;
}

/** Half-edited text per file, so switching tabs does not lose it. */
const useTexts = create<Record<string, Typed>>(() => ({}));

// Two workspaces copied from each other have the same IDs.
keepApart(
  () => useTexts.getState(),
  (texts) => useTexts.setState(texts, true),
);

const keptKey = (id: string): string => `dataset yaml text ${id}`;

const fileOf = (texts: Record<string, Typed>, id: string): Typed | undefined =>
  texts[id] ?? recall<Typed | null>(keptKey(id), null) ?? undefined;

const isDirty = (id: string): boolean => {
  const file = fileOf(useTexts.getState(), id);
  return file !== undefined && file.text !== file.saved;
};

/** Unsaved text is recorded, so reloading or closing the app does not lose it. */
function put(id: string, file: Typed | undefined): void {
  useTexts.setState({ [id]: file as Typed });
  const dirty = file !== undefined && file.text !== file.saved;
  if (dirty || recall(keptKey(id), null)) remember(keptKey(id), dirty ? file : null);
}

async function read(id: string): Promise<void> {
  const isHere = whileHere();
  const { text, revision } = await call('dataset.text', { id });
  if (isHere()) put(id, { text, saved: text, revision });
}

export function YamlTab({ tab: { id } }: { tab: TabData }) {
  const file = useTexts((texts) => texts[id]);
  const [problem, setProblem] = useState<string | null>(null);
  useEffect(() => {
    const kept = fileOf(useTexts.getState(), id);
    if (!kept) read(id).catch((error) => setProblem(errorMessage(error)));
    else {
      useTexts.setState({ [id]: kept });
      // Closing and reopening has to show the file as is, unless there is unsaved text.
      if (!isDirty(id)) void read(id).catch(() => {});
    }
  }, [id]);

  const save = async () => {
    const now = useTexts.getState()[id];
    if (!now) return;
    const isHere = whileHere();
    try {
      const { revision } = await call('dataset.saveText', {
        id,
        text: now.text,
        revision: now.revision,
      });
      if (!isHere()) return;
      const typed = useTexts.getState()[id];
      put(id, { text: typed?.text ?? now.text, saved: now.text, revision });
      setProblem(null);
      toast(t('Saved'));
    } catch (error) {
      setProblem(errorMessage(error));
    }
  };
  const saveKeys = useShortcut('file.save');
  const keys = useSaveKeys(() => void save());
  const reload = async () => {
    if (!(await leaveYaml([{ type: TEXT_TAB, id }]))) return;
    setProblem(null);
    read(id).catch((error) => setProblem(errorMessage(error)));
  };

  return (
    <div className={styles.text} {...keys}>
      <header className={styles.head}>
        <FileCode2 size={16} aria-hidden />
        <span className={styles.name}>{t('Dataset file')}</span>
        <Button size="sm" onClick={() => void reload()}>
          {t('Reload from file')}
        </Button>
        <Button
          size="sm"
          icon={Save}
          shortcut={saveKeys}
          disabled={!file || file.text === file.saved}
          onClick={() => void save()}
        >
          {t('Save')}
        </Button>
      </header>
      {problem && <Banner kind="error">{problem}</Banner>}
      {file && (
        <CodeEditor
          label={t('YAML content')}
          language="yaml"
          value={file.text}
          stateKey={`dataset yaml ${id}`}
          onChange={(text) => put(id, { ...file, text })}
          className={styles.editor}
        />
      )}
    </div>
  );
}

export function YamlLabel({ tab: { id } }: { tab: TabData }) {
  const name = useTree(({ nodes }) => nodes[id]?.name ?? '');
  const file = useTexts((texts) => fileOf(texts, id));
  const dirty = file !== undefined && file.text !== file.saved;
  const title = name ? `${name}.yaml` : t('Deleted dataset');
  return (
    <>
      <FileCode2 size={13} aria-hidden />
      <span>{`${title}${dirty ? ' •' : ''}`}</span>
    </>
  );
}

export async function leaveYaml(tabs: TabData[]): Promise<boolean> {
  if (!tabs.some(({ id }) => isDirty(id))) return true;
  const sure = await confirm({
    title: t('Discard unsaved text?'),
    message: t("The YAML you typed hasn't been written to the file."),
    confirmLabel: t('Discard'),
    danger: true,
  });
  if (sure) for (const { id } of tabs) put(id, undefined);
  return sure;
}

onEngine('itemsChanged', ({ added, changed, removed }) => {
  // With unsaved text the tab stays, so undoing the delete lets you keep saving.
  for (const tab of allTabs()) {
    if (tab.type !== TEXT_TAB || !removed.includes(tab.id) || isDirty(tab.id)) continue;
    removeTab(tab);
    forgetClosed(tab);
    put(tab.id, undefined);
  }
  // If the file changed outside and nothing was typed, show the new version at once.
  for (const id of [...added, ...changed]) {
    if (useTexts.getState()[id] && !isDirty(id)) void read(id).catch(() => {});
  }
});
