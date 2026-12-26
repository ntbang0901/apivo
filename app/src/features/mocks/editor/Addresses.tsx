import { Copy, FileQuestion, Plus } from 'lucide-react';
import type { MockDoc, MockEndpoints } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { editDoc } from '@/state/docs';
import { openExample, openItem } from '@/state/tabs';
import { reloadTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { ItemName, namedOr } from '@/ui/ItemName';
import { MethodLabel } from '@/ui/Labels';
import { EmptyState } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { activeScenario } from '../scenarios';
import { copyUrl, useRunningMock } from '../state';
import styles from './Addresses.module.css';

interface Props {
  id: string;
  doc: MockDoc;
  url: string;
  found: MockEndpoints | null;
}

/** Giá trị của "để mock tự chọn ví dụ". */
const AUTO = '';

export function Addresses({ id, doc, url, found }: Props) {
  const running = useRunningMock(id);
  // Lỗi của cả mock đã có dải báo ở trên, đừng mời thêm ví dụ vào collection không còn.
  if (!found || (found.problem && !found.endpoints.length)) return null;
  if (!found.endpoints.length) {
    return (
      <EmptyState
        icon={FileQuestion}
        title={t('Chưa có địa chỉ nào')}
        actions={
          doc.collection && (
            <Button onClick={() => openItem(doc.collection ?? '')}>{t('Mở collection')}</Button>
          )
        }
      >
        {t(
          'Thêm request vào collection, gửi nó rồi bấm "Lưu thành ví dụ". Mock trả lời bằng ví dụ đó.',
        )}
      </EmptyState>
    );
  }
  const scenario = activeScenario(doc, running?.scenario);
  const pin = (request: string, example: string) => {
    editDoc<'mock'>(id, (mock) => ({
      scenarios: mock.scenarios.map((one) => {
        if (one.name !== scenario?.name) return one;
        const { [request]: _, ...others } = one.pins;
        return { ...one, pins: example === AUTO ? others : { ...others, [request]: example } };
      }),
    }));
  };
  const addExample = async (request: string) => {
    const made = await attempt(t('Chưa tạo được ví dụ'), () => call('mock.example', { request }));
    if (!made) return;
    await reloadTree();
    openExample(made.example);
  };
  return (
    <>
      {doc.scenarios.length > 1 && scenario && (
        <p className={styles.note}>
          {t('Ghim ví dụ ở đây được ghi vào kịch bản "{name}". Nhớ lưu để mock dùng.', {
            name: scenario.name,
          })}
        </p>
      )}
      <ul className={styles.list} aria-label={t('Địa chỉ mock trả lời')}>
        {found.endpoints.map((one) => {
          const pinned = scenario?.pins[one.request] ?? AUTO;
          const count = running?.counts.requests[one.request] ?? 0;
          const name = namedOr(one.name);
          return (
            <li key={one.request} className={styles.row}>
              <MethodLabel method={one.method} />
              <button
                type="button"
                className={styles.path}
                title={`${one.path}\n${name}`}
                onClick={() => openItem(one.request)}
              >
                <code>{one.path}</code>
                <span className={styles.name}>
                  <ItemName name={one.name} />
                </span>
              </button>
              <span className={styles.count}>
                {running && running.run !== null && t('{count} lần gọi', { count })}
              </span>
              {one.examples.length ? (
                <Select
                  size="sm"
                  className={styles.example}
                  label={t('Ví dụ trả về của {name}', { name })}
                  value={pinned}
                  options={[
                    {
                      value: AUTO,
                      label: t('Tự chọn ({count} ví dụ)', { count: one.examples.length }),
                    },
                    ...one.examples.map((example) => ({
                      value: example.id,
                      label: `${example.status} · ${namedOr(example.name)}`,
                    })),
                  ]}
                  onChange={(example) => pin(one.request, example)}
                />
              ) : (
                <Button size="sm" icon={Plus} onClick={() => void addExample(one.request)}>
                  {t('Tạo ví dụ')}
                </Button>
              )}
              <IconButton
                label={t('Chép URL của {name}', { name })}
                icon={Copy}
                size="sm"
                onClick={() => void copyUrl(`${url}${one.path}`)}
              />
            </li>
          );
        })}
      </ul>
    </>
  );
}
