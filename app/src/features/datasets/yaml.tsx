import { Prec } from '@codemirror/state';
import { keymap } from '@codemirror/view';
import { FileCode2, Save } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { create } from 'zustand';
import { CodeEditor } from '@/editor/CodeEditor';
import { call, errorMessage, whileHere } from '@/engine/client';
import { t } from '@/i18n';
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
import styles from './yaml.module.css';

export const TEXT_TAB = 'datasetText';

export const openYaml = (id: string) => openTab({ type: TEXT_TAB, id });

interface Typed {
  text: string;
  saved: string;
  revision: string;
}

/** Chữ đang sửa dở của từng file, để chuyển tab không mất. */
const useTexts = create<Record<string, Typed>>(() => ({}));

// Hai workspace chép từ nhau có cùng ID.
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

/** Chữ chưa lưu được ghi lại, để tải lại hay tắt app không mất. */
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
      // Đóng rồi mở lại phải thấy đúng file, trừ khi còn chữ chưa lưu.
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
      toast(t('Đã lưu'));
    } catch (error) {
      setProblem(errorMessage(error));
    }
  };
  const latest = useRef(save);
  latest.current = save;
  const keys = useMemo(
    () =>
      Prec.highest(
        keymap.of([
          {
            key: 'Mod-s',
            run: () => {
              void latest.current();
              return true;
            },
          },
        ]),
      ),
    [],
  );
  const reload = () => {
    setProblem(null);
    read(id).catch((error) => setProblem(errorMessage(error)));
  };

  return (
    <div className={styles.text} data-own-keys="Mod+S">
      <header className={styles.head}>
        <FileCode2 size={16} aria-hidden />
        <span className={styles.name}>{t('File của dataset')}</span>
        <Button size="sm" onClick={reload}>
          {t('Đọc lại từ file')}
        </Button>
        <Button
          size="sm"
          icon={Save}
          shortcut="Mod+S"
          disabled={!file || file.text === file.saved}
          onClick={() => void save()}
        >
          {t('Lưu')}
        </Button>
      </header>
      {problem && <Banner kind="error">{problem}</Banner>}
      {file && (
        <CodeEditor
          label={t('Nội dung YAML')}
          language="yaml"
          value={file.text}
          stateKey={`dataset yaml ${id}`}
          extensions={keys}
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
  const title = name ? `${name}.yaml` : t('Dataset đã xóa');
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
    title: t('Bỏ chữ chưa lưu?'),
    message: t('Phần YAML vừa gõ chưa được ghi vào file.'),
    confirmLabel: t('Bỏ đi'),
    danger: true,
  });
  if (sure) for (const { id } of tabs) put(id, undefined);
  return sure;
}

onEngine('itemsChanged', ({ added, changed, removed }) => {
  // Còn chữ chưa lưu thì tab ở lại, để hoàn tác việc xóa là lưu tiếp được.
  for (const tab of allTabs()) {
    if (tab.type !== TEXT_TAB || !removed.includes(tab.id) || isDirty(tab.id)) continue;
    removeTab(tab);
    forgetClosed(tab);
    put(tab.id, undefined);
  }
  // File đổi ở ngoài mà chưa gõ gì thì hiện bản mới luôn.
  for (const id of [...added, ...changed]) {
    if (useTexts.getState()[id] && !isDirty(id)) void read(id).catch(() => {});
  }
});
