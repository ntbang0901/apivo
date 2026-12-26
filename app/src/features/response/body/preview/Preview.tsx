import { useState } from 'react';
import type { ContentKind, ViewInfo, ViewOf } from '@/engine/api';
import { responseUrl } from '@/engine/client';
import { t } from '@/i18n';
import { EventsView } from './EventsView';
import { ImageView } from './ImageView';
import styles from './Preview.module.css';
import { TableView } from './TableView';
import { Unreadable } from './Unreadable';

interface Props {
  view: ViewOf;
  info: ViewInfo;
}

/** Nội dung ở dạng dễ đọc nhất: trang, ảnh, tiếng, phim, bảng hoặc các sự kiện. */
export function Preview({ view, info: { kind, charset, svg } }: Props) {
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
  if (kind === 'audio' || kind === 'video') return <Player kind={kind} url={url} />;
  return <TableView view={view} />;
}

function Player({ kind, url }: { kind: ContentKind; url: string }) {
  const [failed, setFailed] = useState(false);
  const fail = () => setFailed(true);
  if (failed) return <Unreadable title={t('Không phát được nội dung này')} />;
  return (
    <div className={styles.media}>
      {/* biome-ignore lint/a11y/useMediaCaption: nội dung từ server, không có phụ đề đi kèm */}
      {kind === 'audio' && <audio src={url} controls onError={fail} />}
      {/* biome-ignore lint/a11y/useMediaCaption: nội dung từ server, không có phụ đề đi kèm */}
      {kind === 'video' && <video src={url} controls className={styles.fit} onError={fail} />}
    </div>
  );
}
