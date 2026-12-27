import clsx from 'clsx';
import { FilePlus, FolderPlus, Link2, TriangleAlert, X } from 'lucide-react';
import { type DragEvent, useState } from 'react';
import type { GrpcDefinition, GrpcProblem } from '@/engine/api';
import { formatNumber, sentence, t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { ask } from '@/ui/dialogs';
import { Select } from '@/ui/Select';
import {
  addDropped,
  type Extra,
  pickFiles,
  pickFolder,
  pickImportFolder,
  pickMissing,
} from './add';
import styles from './Definition.module.css';

type Source = 'above' | 'server' | 'files';

interface Props {
  value: GrpcDefinition | null;
  onChange: (value: GrpcDefinition | null) => void;
  /** Tên của lựa chọn không đặt gì ở cấp này. */
  unset?: string;
  /** Câu nói cấp trên đang đặt gì, hiện khi chọn theo cấp trên. */
  above: string;
  /** Chỗ sai tìm thấy khi đọc những file này. */
  problems: GrpcProblem[];
}

const sourceOf = (value: GrpcDefinition | null): Source => {
  if (!value) return 'above';
  return value.reflection ? 'server' : 'files';
};

const merged = (old: string[], more: string[]) => [...new Set([...old, ...more])];

/** Định nghĩa protobuf lấy ở đâu: cấp trên, hỏi server, hay file. */
export function DefinitionEditor({ value, onChange, unset, above, problems }: Props) {
  const [isOver, setOver] = useState(false);
  const files = value?.files ?? [];
  const importPaths = value?.importPaths ?? [];
  const source = sourceOf(value);
  const add = async (found: Promise<Extra | null>) => {
    const extra = await found;
    if (!extra) return;
    onChange({
      reflection: false,
      files: merged(files, extra.files),
      importPaths: merged(importPaths, extra.importPaths),
    });
  };
  const addLink = async () => {
    const link = await ask({
      title: t('Thêm link file định nghĩa'),
      label: t('Link https tới file .proto hoặc .protoset'),
      placeholder: 'https://example.com/api/service.proto',
      check: (text) =>
        /^https:\/\/\S+$/.test(text.trim()) ? null : t('Link phải bắt đầu bằng https://'),
    });
    if (link) await add(Promise.resolve({ files: [link], importPaths: [] }));
  };
  const choose = (next: Source) => {
    if (next === 'above') return onChange(null);
    onChange({ reflection: next === 'server', files, importPaths });
  };
  const drop = (event: DragEvent) => {
    if (!event.dataTransfer.types.includes('Files')) return;
    event.preventDefault();
    setOver(false);
    void add(addDropped(event.dataTransfer));
  };
  const missing = [...new Set(problems.flatMap((problem) => problem.missing ?? []))];
  return (
    <section
      className={clsx(styles.editor, isOver && styles.over)}
      aria-label={t('Định nghĩa protobuf')}
      onDragOver={(event) => {
        if (!event.dataTransfer.types.includes('Files')) return;
        event.preventDefault();
        setOver(true);
      }}
      onDragLeave={() => setOver(false)}
      onDrop={drop}
    >
      <div className={styles.line}>
        <Select<Source>
          label={t('Lấy định nghĩa từ')}
          value={source}
          options={[
            { value: 'above', label: unset ?? t('Theo cấp trên') },
            { value: 'server', label: t('Hỏi server (reflection)') },
            { value: 'files', label: t('File .proto') },
          ]}
          onChange={choose}
        />
        {source === 'above' && <span className={styles.hint}>{above}</span>}
      </div>
      {source !== 'server' && (
        <div className={styles.tools}>
          <Button size="sm" icon={FilePlus} onClick={() => void add(pickFiles())}>
            {t('Thêm file…')}
          </Button>
          <Button size="sm" icon={FolderPlus} onClick={() => void add(pickFolder())}>
            {t('Thêm thư mục…')}
          </Button>
          <Button size="sm" icon={Link2} onClick={() => void addLink()}>
            {t('Thêm link…')}
          </Button>
          <span className={styles.hint}>{t('hoặc kéo file, thư mục vào đây')}</span>
        </div>
      )}
      {/* Chỗ hỏng đứng trên danh sách file, để nút sửa không tụt xuống dưới mép khung. */}
      {!!problems.length && (
        <ul className={styles.problems} aria-label={t('Chỗ hỏng trong định nghĩa')}>
          {problems.map((problem, index) => (
            // Chỗ hỏng không có gì riêng để làm khóa.
            <li key={index}>
              <TriangleAlert size={13} aria-hidden />
              <span className="selectable">
                {problem.file &&
                  `${problem.file}${problem.line ? `:${formatNumber(problem.line)}` : ''}: `}
                {sentence(problem.text)}
              </span>
            </li>
          ))}
        </ul>
      )}
      {/* Chỗ thiếu của file cấp trên thì sửa ở cấp đó, thêm ở đây là đè mất định nghĩa của nó. */}
      {source === 'files' && missing.length > 0 && (
        <div className={styles.tools}>
          <Button size="sm" variant="primary" onClick={() => void add(pickMissing(missing))}>
            {t('Chọn thư mục chứa {name}', { name: missing[0] ?? '' })}
          </Button>
        </div>
      )}
      {source === 'files' && (
        <>
          <List
            title={t('File định nghĩa')}
            rows={files}
            empty={t('Chưa có file nào, nên app vẫn hỏi server.')}
            isBroken={(file) =>
              problems.some((problem) => problem.file && file.endsWith(problem.file))
            }
            onRemove={(file) =>
              onChange({
                reflection: false,
                files: files.filter((one) => one !== file),
                importPaths,
              })
            }
          />
          <List
            title={t('Đường import')}
            rows={importPaths}
            empty={t('Thư mục chứa các file ở trên được tự thêm.')}
            onRemove={(path) =>
              onChange({
                reflection: false,
                files,
                importPaths: importPaths.filter((one) => one !== path),
              })
            }
          />
          <div className={styles.tools}>
            <Button size="sm" variant="ghost" onClick={() => void add(pickImportFolder())}>
              {t('Thêm thư mục import…')}
            </Button>
          </div>
        </>
      )}
    </section>
  );
}

interface ListProps {
  title: string;
  rows: string[];
  empty: string;
  isBroken?: (row: string) => boolean;
  onRemove: (row: string) => void;
}

function List({ title, rows, empty, isBroken, onRemove }: ListProps) {
  return (
    <div>
      <h3 className={styles.title}>{title}</h3>
      {!rows.length && <p className={styles.hint}>{empty}</p>}
      <ul className={styles.files} aria-label={title}>
        {rows.map((row) => (
          <li key={row} className={clsx(isBroken?.(row) && styles.broken)}>
            {isBroken?.(row) && <TriangleAlert size={13} aria-hidden />}
            <span className={styles.path} title={row}>
              {row}
            </span>
            {/^([a-z]:)?[\\/]/i.test(row) && (
              <span className={styles.hint}>{t('máy khác không có file này')}</span>
            )}
            <IconButton
              label={t('Bỏ {name}', { name: row })}
              icon={X}
              size="sm"
              onClick={() => onRemove(row)}
            />
          </li>
        ))}
      </ul>
    </div>
  );
}
