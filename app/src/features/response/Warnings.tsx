import type { SendReport } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { Button } from '@/ui/Button';
import { LongText } from '@/ui/LongText';
import { Banner } from '@/ui/Notice';
import { declare } from './declare';

/** Số nút khai báo hiện cùng lúc. Khai báo xong rồi gửi lại thì tới lượt các biến còn lại. */
const MOST = 3;
const LONG = 240;

/** Những điều nên biết về lần gửi, và nút khai báo từng biến còn thiếu. */
export function Warnings({ id, report }: { id: string; report: SendReport }) {
  const { warnings, missingVariables } = report;
  if (!warnings.length) return null;
  return (
    <Banner
      kind="warn"
      actions={missingVariables.slice(0, MOST).map((name) => (
        <Button key={name} size="sm" onClick={() => void declare(id, name)}>
          {t('Khai báo {name}', { name })}
        </Button>
      ))}
    >
      {[...new Set(warnings)].map((warning) => (
        <div key={warning}>
          <LongText text={sentence(warning)} limit={LONG} />
        </div>
      ))}
    </Banner>
  );
}
