import { MoreHorizontal } from 'lucide-react';
import type { SendReport } from '@/engine/api';
import { t } from '@/i18n';
import { formatBytes, formatMs } from '@/i18n/units';
import { contributions, responseMenu } from '@/shell/registry';
import { useSends } from '@/state/send';
import { IconButton } from '@/ui/Button';
import { Badge, StatusBadge } from '@/ui/Labels';
import { Menu } from '@/ui/Menu';
import { Tooltip } from '@/ui/Tooltip';
import styles from './Summary.module.css';

interface Props {
  id: string;
  onNetwork: () => void;
}

/** Trạng thái, thời gian và dung lượng, luôn thấy dù đang xem mục nào. */
export function Summary({ id, onNetwork }: Props) {
  const report = useSends((state) => state.reports[id]);
  if (!report) return null;
  const { response, state } = report;
  if (!response) {
    return (
      <Badge tone={state === 'failed' || state === 'notSent' ? 'error' : 'plain'}>
        {
          {
            answered: '',
            failed: t('Không có response'),
            notSent: t('Chưa gửi'),
            skipped: t('Đã bỏ qua'),
            cancelled: t('Đã hủy'),
          }[state]
        }
      </Badge>
    );
  }
  const { bodyBytes, headerBytes, size } = response;
  return (
    <div className={styles.summary}>
      <StatusBadge status={response.status} reason={response.reason} />
      <Tooltip content={t('Xem thời gian của từng chặng')}>
        <button type="button" className={styles.number} onClick={onNetwork}>
          {formatMs(report.elapsed)}
        </button>
      </Tooltip>
      <Tooltip
        content={
          <div className={styles.sizes}>
            <span>{t('Body')}</span>
            <span>{formatBytes(size)}</span>
            {bodyBytes !== size && (
              <>
                <span>{t('Body khi đi qua mạng')}</span>
                <span>{formatBytes(bodyBytes)}</span>
              </>
            )}
            <span>{t('Headers')}</span>
            <span>{formatBytes(headerBytes)}</span>
          </div>
        }
      >
        <button type="button" className={styles.number} onClick={onNetwork}>
          {formatBytes(size)}
        </button>
      </Tooltip>
      <More id={id} report={report} />
    </div>
  );
}

function More({ id, report }: { id: string; report: SendReport }) {
  if (!contributions('responseMenus').length) return null;
  return (
    <Menu align="end" items={() => responseMenu(id, report)}>
      <IconButton label={t('Việc khác với response')} icon={MoreHorizontal} size="sm" />
    </Menu>
  );
}
