import { File as FileIcon, FolderOpen, X } from 'lucide-react';
import { useRows } from '@/editor/rows';
import { Cell, Table, TableRow } from '@/editor/Table';
import { TableSection } from '@/editor/TableSection';
import { VariableField } from '@/editor/VariableField';
import type { PartDoc, VisibleVariable } from '@/engine/api';
import { headerValues } from '@/features/parts/headerNames';
import { t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { blankPart } from '@/state/blank';
import { IconButton } from '@/ui/Button';
import { Select } from '@/ui/Select';
import { partsAsText } from './bulkParts';
import { fileName } from './files';
import styles from './PartsTable.module.css';
import { usePickFiles } from './pick';

interface Props {
  parts: PartDoc[];
  onChange: (parts: PartDoc[]) => void;
  variables: VisibleVariable[];
}

/** Các phần của `multipart/form-data`. Mỗi phần là chữ hoặc một hay nhiều file. */
export function PartsTable(props: Props) {
  const { parts, onChange, variables } = props;
  return (
    <TableSection
      label="form-data"
      rows={parts}
      onChange={onChange}
      variables={variables}
      format={partsAsText}
    >
      <Rows {...props} />
    </TableSection>
  );
}

function Rows({ parts, onChange, variables }: Props) {
  const { list, update, remove, move } = useRows({ rows: parts, onChange, blank: blankPart });
  const columns = [t('Tên'), t('Giá trị'), 'Content-Type', t('Mô tả')];
  return (
    <Table label="form-data" columns={columns} onMove={move}>
      {list.map(({ key, row, extra }, index) => {
        const number = index + 1;
        const change = (some: Partial<PartDoc>) => update(index, some);
        return (
          <TableRow
            key={key}
            index={index}
            extra={extra}
            name={row.name}
            enabled={row.enabled}
            onToggle={(enabled) => change({ enabled })}
            onRemove={() => remove(index)}
          >
            <Cell className={styles.name}>
              <VariableField
                plain
                label={t('Tên, dòng {row}', { row: number })}
                value={row.name}
                onChange={(name) => change({ name })}
                variables={variables}
                placeholder={extra ? t('Tên') : undefined}
                dim={!row.enabled}
              />
              <Select
                plain
                size="sm"
                label={t('Loại, dòng {row}', { row: number })}
                value={row.type}
                options={[
                  { value: 'text', label: t('Chữ') },
                  { value: 'file', label: t('File') },
                ]}
                onChange={(type) => change({ type })}
              />
            </Cell>
            <Cell>
              {row.type === 'file' ? (
                <Files part={row} onChange={change} />
              ) : (
                <VariableField
                  plain
                  multiline
                  label={t('Giá trị, dòng {row}', { row: number })}
                  value={row.value}
                  onChange={(value) => change({ value })}
                  variables={variables}
                  placeholder={extra ? t('Giá trị') : undefined}
                  dim={!row.enabled}
                />
              )}
            </Cell>
            <Cell>
              <VariableField
                plain
                label={t('Content-Type, dòng {row}', { row: number })}
                value={row.contentType}
                onChange={(contentType) => change({ contentType })}
                variables={variables}
                suggestions={headerValues('content-type')}
                placeholder={extra ? undefined : t('Tự chọn')}
                dim={!row.enabled}
              />
            </Cell>
            <Cell>
              <input
                className={styles.description}
                aria-label={t('Mô tả, dòng {row}', { row: number })}
                value={row.description}
                placeholder={extra ? t('Mô tả') : undefined}
                onChange={(event) => change({ description: event.target.value })}
              />
            </Cell>
          </TableRow>
        );
      })}
    </Table>
  );
}

function Files({ part, onChange }: { part: PartDoc; onChange: (some: Partial<PartDoc>) => void }) {
  const pick = usePickFiles();
  const { files } = part;
  const content = files.length ? '' : part.content;
  return (
    <div className={styles.files}>
      {files.map((file) => (
        <Chosen
          key={file}
          name={fileName(file)}
          title={file}
          onRemove={() => onChange({ files: files.filter((one) => one !== file) })}
        />
      ))}
      {content && (
        <Chosen
          name={part.fileName || t('Không tên')}
          title={t('Nội dung file nằm ngay trong collection, không đọc từ máy')}
          size={sizeOfBase64(content)}
          onRemove={() => onChange({ content: '' })}
        />
      )}
      <IconButton
        label={t('Chọn file…')}
        icon={FolderOpen}
        size="sm"
        onClick={async () => {
          const added = await pick(true);
          if (added.length) onChange({ files: [...new Set([...files, ...added])], content: '' });
        }}
      />
      {!files.length && !content && <span className={styles.empty}>{t('Chưa chọn file')}</span>}
    </div>
  );
}

const sizeOfBase64 = (text: string) => Math.floor((text.replace(/[\s=]/g, '').length * 3) / 4);

interface ChosenProps {
  name: string;
  title: string;
  size?: number;
  onRemove: () => void;
}

function Chosen({ name, title, size, onRemove }: ChosenProps) {
  return (
    <span className={styles.file} title={title}>
      <FileIcon size={12} aria-hidden />
      <span className={styles.fileName}>{name}</span>
      {size !== undefined && <span className={styles.size}>{formatBytes(size)}</span>}
      <button type="button" aria-label={t('Bỏ file {name}', { name })} onClick={onRemove}>
        <X size={11} aria-hidden />
      </button>
    </span>
  );
}
