use s1post_local::HistoryEntry;
use s1post_mock::{CallRecord, MockCounts};
use serde::Serialize;
use tokio::sync::broadcast::{Receiver, error::RecvError};
use ts_rs::TS;

use crate::domain::{
    asks::Ask,
    console::ConsoleEntry,
    dataset::DatasetTrouble,
    keystore::KeystoreSignInView,
    login::LoginView,
    monitor::MonitorPoint,
    run::result::{RunCounts, RunEntry, RunRow},
    socket::{SocketClosed, SocketHeartbeat, SocketRetry, SocketState},
    sync::LinkState,
    workspace::CloneStage,
};

/// Tin báo cho mọi cửa sổ khi có gì đổi mà không phải do chính cửa sổ đó vừa làm.
#[derive(Clone, Debug, Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AppEvent {
    /// Phần tử được thêm, sửa hay xóa, kể cả khi file bị sửa từ bên ngoài.
    ItemsChanged {
        added: Vec<String>,
        changed: Vec<String>,
        removed: Vec<String>,
        /// Thứ tự hoặc chỗ đứng trong cây đã đổi.
        moved: bool,
    },
    TrashChanged,
    /// `pm.state` của một mock code vừa đổi.
    MockStateChanged {
        id: String,
    },
    /// Monitor của workspace được thêm, sửa, xóa, bật, tắt, hoặc tiến trình khác vừa chạy chúng.
    MonitorsChanged,
    /// Một monitor vừa xong một lượt.
    MonitorRan {
        monitor: String,
        point: MonitorPoint,
    },
    /// Nháp được ghi hoặc bỏ. Mọi cửa sổ cùng mở một workspace dùng chung nháp.
    DraftChanged {
        id: String,
        /// Cửa sổ vừa ghi, để nó khỏi nghe lại chính mình.
        window: Option<String>,
    },
    /// Tên, mô tả, màu hoặc môi trường mặc định của workspace đang mở đã đổi.
    WorkspaceChanged,
    /// Danh sách workspace trên máy này đã đổi.
    WorkspacesChanged,
    /// Thư mục đã sang chỗ khác. Cửa sổ phải mở lại ở chỗ mới.
    WorkspaceMoved {
        path: String,
    },
    /// Không còn thấy thư mục của workspace đang mở.
    WorkspaceLost,
    /// Workspace đang mở vừa bị xóa.
    WorkspaceRemoved,
    /// Một lần gửi vừa sang bước khác, trước khi có response.
    Sending {
        send: String,
        /// `máy:cổng` đang mở kết nối tới. `null` là đã nối được và đợi server trả lời.
        connecting: Option<String>,
    },
    /// Một lần gửi bắt đầu hoặc thôi đợi giá trị từ kho bí mật ngoài. Nhiều kho có thể cùng được đợi.
    ReadingStore {
        send: String,
        store: String,
        done: bool,
    },
    /// Response của một lần gửi đang về và vừa có thêm. Đọc bằng `response.incoming`.
    Receiving {
        send: String,
        /// Tên của response trong bộ nhớ.
        id: String,
        /// Tăng khi server được hỏi lại, ví dụ Digest: phần đã đọc trước đó bỏ đi.
        turn: u32,
        status: u16,
        bytes: u64,
        /// Số sự kiện SSE đã trọn.
        events: u64,
        /// Đã nhận xong, lần gửi chỉ còn chạy script sau response.
        done: bool,
    },
    CloneProgress {
        job: String,
        stage: CloneStage,
        /// Phần trăm của chặng này.
        percent: u8,
    },
    /// Giá trị riêng của biến trong các scope này đã đổi, thường là do script.
    ValuesChanged {
        scopes: Vec<String>,
    },
    CookiesChanged,
    /// Có token vừa được lấy, làm mới, chọn hay xóa.
    TokensChanged,
    /// Một lần đăng nhập đang chờ vừa sang bước khác.
    LoginChanged {
        login: LoginView,
    },
    /// Một file `.env` đang theo dõi vừa đổi, hoặc danh sách file theo dõi đã khác.
    EnvFilesChanged,
    SettingsChanged,
    HistoryAdded {
        entry: HistoryEntry,
    },
    HistoryChanged,
    Console {
        entries: Vec<ConsoleEntry>,
    },
    /// Mục, khóa, kho ngoài hoặc quyền dùng két đã đổi.
    VaultChanged,
    /// Một lần đăng nhập kho ngoài sang bước khác.
    KeystoreSignIn {
        view: KeystoreSignInView,
    },
    /// Một lần gửi hay một lần chạy đang đứng đợi người dùng. Trả lời bằng `asks.answer`, hoặc
    /// `vault.unlock` khi nó đợi két mở.
    Asked {
        ask: Ask,
    },
    /// Câu hỏi này đã có trả lời, hoặc lần gửi đã bị hủy.
    AskClosed {
        id: u64,
    },
    RunStarted {
        entry: RunEntry,
    },
    /// Những request vừa xong, gom lại chừng mỗi 100 ms.
    RunProgress {
        run: i64,
        rows: Vec<RunRow>,
        counts: RunCounts,
        /// Mili giây từ lúc bắt đầu.
        elapsed: f64,
        /// Request đang chạy, là vị trí trong danh sách request của lần chạy.
        now: Option<u32>,
    },
    RunEnded {
        entry: RunEntry,
    },
    /// Danh sách các lần chạy đã đổi: xóa, đưa lại hoặc nhập vào.
    RunsChanged,
    /// Một nguồn đang được nạp: đã đọc `done` trên `total` byte của file.
    DataProgress {
        job: String,
        source: String,
        done: f64,
        total: f64,
    },
    DataReady {
        dataset: String,
        source: String,
    },
    /// Câu đang chạy đã có thêm dòng. `done` là đã chạy xong, kể cả khi hỏng giữa chừng.
    QueryProgress {
        job: String,
        rows: f64,
        done: bool,
        trouble: Option<DatasetTrouble>,
    },
    /// File dữ liệu trong `datasets/` vừa đổi.
    DataFilesChanged,
    /// Kho tin của một phiên đã đổi. Gom lại chừng mỗi 100 ms, không mang nội dung.
    LiveChanged {
        log: String,
        /// Số tin đã vào từ lần xóa gần nhất, kể cả những tin đã bị bỏ.
        total: u64,
        /// Số thứ tự của tin mới nhất, 0 khi đang trống.
        last: u64,
        dropped: u64,
    },
    /// Mức xử lý, danh sách bỏ qua, mẫu riêng hay kết quả quét bí mật đã đổi.
    ScanChanged,
    /// Đang quét bí mật.
    ScanProgress {
        job: String,
        /// Số workspace đã quét xong.
        done: u32,
        total: u32,
        /// ID của workspace đang quét.
        workspace: String,
    },
    /// Một mock vừa bật, tắt, đổi kịch bản, hoặc lịch sử chạy của mock đã đổi.
    MocksChanged,
    /// Whoever remembers a scenario by name, such as run settings not saved yet, has to follow.
    ScenarioRenamed {
        mock: String,
        from: String,
        to: String,
    },
    /// Những lời gọi mock vừa nhận, gom lại chừng mỗi 100 ms.
    MockCalls {
        #[ts(type = "number")]
        run: i64,
        /// Trống khi quá nhiều dòng cùng lúc: giao diện đọc lại từ nhật ký.
        rows: Vec<CallRecord>,
        counts: MockCounts,
    },
    /// Một phiên WebSocket sang trạng thái khác, hoặc server vừa ping.
    SocketChanged {
        session: String,
        state: SocketState,
        retry: Option<SocketRetry>,
        closed: Option<SocketClosed>,
        heartbeat: SocketHeartbeat,
        step: u64,
    },
    /// Server đã thêm, bỏ, đăng nhập hay đăng xuất.
    RemotesChanged,
    /// Trạng thái đồng bộ của workspace đang mở đã đổi.
    SyncChanged {
        state: LinkState,
    },
    /// Có sự kiện bị rơi vì nơi nghe quá chậm. Giao diện phải đọc lại mọi thứ.
    Resync,
}

#[derive(Clone, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Envelope {
    /// `null` là chuyện của cả app.
    pub workspace: Option<String>,
    pub event: AppEvent,
}

/// Dòng tin tới một cửa sổ.
pub struct Events(pub(crate) Receiver<Envelope>);

impl Events {
    /// Tin kế tiếp, hoặc `None` khi app đã đóng. Nghe quá chậm thì nhận [`AppEvent::Resync`] thay
    /// cho những tin đã rơi.
    pub async fn next(&mut self) -> Option<Envelope> {
        match self.0.recv().await {
            Ok(envelope) => Some(envelope),
            Err(RecvError::Lagged(_)) => Some(Envelope {
                workspace: None,
                event: AppEvent::Resync,
            }),
            Err(RecvError::Closed) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use tokio::sync::broadcast;

    use super::*;

    #[tokio::test]
    async fn a_listener_that_fell_behind_is_told_to_start_over() {
        let (sender, receiver) = broadcast::channel(2);
        let mut events = Events(receiver);
        for event in [
            AppEvent::TrashChanged,
            AppEvent::CookiesChanged,
            AppEvent::HistoryChanged,
        ] {
            let workspace = Some("w".into());
            sender.send(Envelope { workspace, event }).unwrap();
        }
        drop(sender);
        let mut heard = vec![];
        while let Some(Envelope { workspace, event }) = events.next().await {
            heard.push((workspace, format!("{event:?}")));
        }
        assert_eq!(
            heard,
            [
                (None, "Resync".to_owned()),
                (Some("w".into()), "CookiesChanged".into()),
                (Some("w".into()), "HistoryChanged".into()),
            ]
        );
    }
}
