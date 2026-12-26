import { Prec } from '@codemirror/state';
import { keymap } from '@codemirror/view';
import { FileCode2, Save } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { create } from 'zustand';
import { CodeEditor } from '@/editor/CodeEditor';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { onEngine } from '@/state/events';
import { openTab, type TabData } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { confirm } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { toast } from '@/ui/toast';
import styles from './yaml.module.css';

export const TEXT_TAB = 'datasetText';

export const openYaml = (id: string) => openTab({ type: TEXT_TAB, id });

/** Chữ đang sửa dở của từng file, để chuyển tab không mất. */
const useTexts = create<Record<string, { text: string; saved: string; revision: string }>>(
  () => ({}),
);

async function read(id: string): Promise<void> {
  const { text, revision } = await call('dataset.text', { id });
  useTexts.setState({ [id]: { text, saved: text, revision } });
}

export function YamlTab({ tab: { id } }: { tab: TabData }) {
  const file = useTexts((texts) => texts[id]);
  const [problem, setProblem] = useState<string | null>(null);
  useEffect(() => {
    if (!useTexts.getState()[id]) read(id).catch((error) => setProblem(errorMessage(error)));
    // Đóng rồi mở lại phải thấy đúng file, trừ khi còn chữ chưa lưu.
    else if (!isDirty(id)) void read(id).catch(() => {});
  }, [id]);

  const save = async () => {
    const now = useTexts.getState()[id];
    if (!now) return;
    try {
      const { revision } = await call('dataset.saveText', {
        id,
        text: now.text,
        revision: now.revision,
      });
      useTexts.setState(({ [id]: typed }) => ({
        [id]: { text: typed?.text ?? now.text, saved: now.text, revision },
      }));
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
          onChange={(text) => useTexts.setState({ [id]: { ...file, text } })}
          className={styles.editor}
        />
      )}
    </div>
  );
}

const isDirty = (id: string): boolean => {
  const file = useTexts.getState()[id];
  return file !== undefined && file.text !== file.saved;
};

export function YamlLabel({ tab: { id } }: { tab: TabData }) {
  const name = useTree(({ nodes }) => nodes[id]?.name ?? '');
  const dirty = useTexts((texts) => texts[id] && texts[id].text !== texts[id].saved);
  return (
    <>
      <FileCode2 size={13} aria-hidden />
      <span>{`${name}.yaml${dirty ? ' •' : ''}`}</span>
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
  if (sure) for (const { id } of tabs) useTexts.setState({ [id]: undefined as never });
  return sure;
}

// File đổi ở ngoài mà chưa gõ gì thì hiện bản mới luôn.
onEngine('itemsChanged', ({ changed }) => {
  for (const id of changed) {
    if (useTexts.getState()[id] && !isDirty(id)) void read(id).catch(() => {});
  }
});
