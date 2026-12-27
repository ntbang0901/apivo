import { KeyRound } from 'lucide-react';
import { useState } from 'react';
import type { ExportPlan } from '@/engine/api';
import { attempt } from '@/features/parts/items';
import { announce, move } from '@/features/parts/moveSecrets';
import { t } from '@/i18n';
import { openPlace } from '@/shell/openPlace';
import { docOf, openDoc } from '@/state/docs';
import { textAt } from '@/state/reveal';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { Checkbox } from '@/ui/Toggle';
import styles from './ExportDialog.module.css';
import { Folded } from './Folded';
import { placeName, plainLabel, secretCount, secretNames } from './texts';

interface Props {
  plan: ExportPlan;
  secrets: boolean;
  localValues: boolean;
  onSecrets: (on: boolean) => void;
  onLocalValues: (on: boolean) => void;
  /** Đóng hộp thoại để đi tới một chỗ. */
  onLeave: () => void;
  /** File của workspace vừa đổi nên phải tính lại. */
  onMoved: () => void;
}

export function Secrets(props: Props) {
  const { plan, secrets, localValues, onSecrets, onLocalValues, onLeave, onMoved } = props;
  const [isMoving, setMoving] = useState(false);
  const count = secretCount(plan);
  // Chỗ chỉ nhận ra theo tên ô, không rõ đoạn nào là bí mật, thì người dùng tự sửa.
  const movable = plan.plain.flatMap(({ item, pointer, from }) =>
    from === undefined ? [] : [{ item, pointer, from }],
  );
  const keep = async () => {
    setMoving(true);
    await attempt(t('Chưa cất được'), async () => {
      announce([{ moved: await move(movable, { kind: 'variable' }) }]);
    });
    setMoving(false);
    onMoved();
  };
  const names = secretNames(plan);
  const go = async (item: string, pointer: string) => {
    onLeave();
    // Body đã lưu không có ô sửa riêng, phải lấy nó ra ở mục Body.
    if (pointer.startsWith('/savedBodies/')) {
      return openPlace(item, { pointer: '/body', from: 0, to: 0 });
    }
    await openDoc(item);
    const doc = docOf(item)?.doc;
    await openPlace(item, { pointer, from: 0, to: doc ? textAt(doc, pointer).length : 0 });
  };
  return (
    <>
      {count > 0 && (
        <section className={styles.part}>
          {/* Ô chọn đứng đầu: chữ bên dưới đổi theo nó mà không đẩy nó chạy chỗ khác. */}
          <Checkbox label={t('Ghi cả giá trị bí mật')} checked={secrets} onChange={onSecrets} />
          {secrets ? (
            <Banner kind="warn">
              {t(
                '{count} giá trị bí mật sẽ nằm trong file ở dạng đọc được: {names}. Ai có file là dùng được.',
                { count, names },
              )}
            </Banner>
          ) : (
            <p>
              {t(
                '{count} giá trị bí mật không nằm trong file: {names}. Biến vẫn có mặt, để trống.',
                { count, names },
              )}
            </p>
          )}
        </section>
      )}
      {plan.localValues > 0 && (
        <section className={styles.part}>
          <Checkbox
            label={t('Ghi giá trị riêng của máy này ({count} biến)', { count: plan.localValues })}
            checked={localValues}
            onChange={onLocalValues}
          />
          <p className={styles.hint}>
            {t('Không chọn thì file ghi giá trị chung mà mọi người cùng thấy.')}
          </p>
        </section>
      )}
      {plan.plain.length > 0 && (
        <section className={styles.part} aria-label={t('Bí mật viết thẳng')}>
          <Banner
            kind="warn"
            actions={
              movable.length > 0 && (
                <Button size="sm" icon={KeyRound} busy={isMoving} onClick={() => void keep()}>
                  {t('Cất vào biến bí mật')}
                </Button>
              )
            }
          >
            {plan.blocked
              ? t(
                  '{count} chỗ viết thẳng mật khẩu hay token. Workspace này đang chặn, nên xử lý xong mới xuất được.',
                  { count: plan.plain.length },
                )
              : t(
                  '{count} chỗ viết thẳng mật khẩu hay token, chúng sẽ nằm trong file. Muốn giữ lại thì cất vào biến bí mật trước.',
                  { count: plan.plain.length },
                )}
          </Banner>
          <Folded
            entries={plan.plain}
            render={(secret) => (
              <li key={`${secret.item}${secret.pointer}`}>
                <span>
                  {placeName(secret)} <span className={styles.hint}>· {plainLabel(secret)}</span>
                </span>
                <button
                  type="button"
                  className={`${styles.link} ${styles.go}`}
                  onClick={() => void go(secret.item, secret.pointer)}
                >
                  {t('Tới chỗ đó')}
                </button>
              </li>
            )}
          />
        </section>
      )}
    </>
  );
}
