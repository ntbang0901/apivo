import { useState } from 'react';
import type { ContentKind, MediaPiece, ViewInfo, ViewOf } from '@/engine/api';
import { responseUrl } from '@/engine/client';
import { t } from '@/i18n';
import { EmptyState } from '@/ui/Notice';
import { EventsView } from './EventsView';
import { ImageView } from './ImageView';
import styles from './Preview.module.css';
import { TableView } from './TableView';
import { Unreadable } from './Unreadable';
import { usePlayable } from './usePlayable';

interface Props {
  view: ViewOf;
  info: ViewInfo;
}

/** Nội dung ở dạng dễ đọc nhất: trang, ảnh, tiếng, phim, bảng hoặc các sự kiện. */
export function Preview({ view, info: { kind, charset, svg, piece } }: Props) {
  const url = responseUrl(view.id);
  if (kind === 'events') return <EventsView view={view} />;
  if (kind === 'html') {
    return (
      <iframe
        title={t('Trang mà server trả về')}
        src={responseUrl(`${view.id}/page/${charset}`)}
        sandbox=""
        className={styles.page}
      />
    );
  }
  if (svg) return <ImageView url={responseUrl(`${view.id}/svg`)} />;
  if (kind === 'pdf') return <iframe title="PDF" src={url} className={styles.page} />;
  if (kind === 'image') return <ImageView url={url} />;
  if (piece) return <PieceOnly piece={piece} />;
  if (kind === 'audio' || kind === 'video') return <Player kind={kind} url={url} />;
  return <TableView view={view} />;
}

/** Trình phát của WebKit gặp một đoạn thì để khung đen, không báo gì. */
function PieceOnly({ piece }: { piece: MediaPiece }) {
  if (piece === 'opening') {
    return (
      <EmptyState title={t('Response này chỉ là phần đầu của file')}>
        {t(
          'Nó mô tả file nhưng chưa có hình hay tiếng nào để phát. Request đang xin một đoạn của file, thường do header Range hoặc tham số như bytestart và byteend. Bỏ chúng đi rồi gửi lại để lấy cả file.',
        )}
      </EmptyState>
    );
  }
  return (
    <EmptyState title={t('Response này chỉ là một đoạn giữa của file')}>
      {t(
        'Đoạn này thiếu phần đầu của file nên không phát riêng được. Request đang xin một đoạn của file, thường do header Range hoặc tham số như bytestart và byteend. Bỏ chúng đi rồi gửi lại để lấy cả file.',
      )}
    </EmptyState>
  );
}

function Player({ kind, url: source }: { kind: ContentKind; url: string }) {
  const [failed, setFailed] = useState(false);
  const fail = () => setFailed(true);
  const url = usePlayable(source, fail);
  if (failed) return <Unreadable title={t('Không phát được nội dung này')} />;
  if (!url) return null;
  return (
    <div className={styles.media}>
      {/* biome-ignore lint/a11y/useMediaCaption: nội dung từ server, không có phụ đề đi kèm */}
      {kind === 'audio' && <audio src={url} controls onError={fail} />}
      {/* biome-ignore lint/a11y/useMediaCaption: nội dung từ server, không có phụ đề đi kèm */}
      {kind === 'video' && <video src={url} controls className={styles.fit} onError={fail} />}
    </div>
  );
}
