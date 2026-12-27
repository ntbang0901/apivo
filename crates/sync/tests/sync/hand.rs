//! Những luật mà chuỗi ngẫu nhiên hiếm khi chạm tới, viết thành từng tình huống. Cuối file là bài
//! bỏ từng luật một để chắc rằng luật nào cũng có người canh.

use std::collections::BTreeSet;

use s1post_store::Content;
use s1post_sync::{Call, Step};
use s1post_wire::{Asked, Op, Push, Question};
use serde_json::{Value, json};

use crate::{
    break_rule,
    mem::{Mem, User, canonical},
    server::{Can, Reply, Server},
    sim::{Client, Net, Setup, one},
};

type Machine = Client<Mem>;

struct Team {
    server: Server,
    an: Machine,
    binh: Machine,
}

const COLLECTION: &str = "c-1";
const FIRST: &str = "r-1";
const SECOND: &str = "r-2";

fn request(name: &str, url: &str) -> Content {
    canonical(json!({ "kind": "request", "name": name, "url": url }))
}

fn sync(client: &mut Machine, server: &mut Server) {
    for _ in 0..60 {
        client.step(server, Net::Fine).unwrap();
        if client.quiet {
            return;
        }
    }
    panic!("{} không yên", client.name);
}

impl Team {
    /// Hai máy đã khớp một collection có hai request.
    fn new() -> Self {
        let mut team = Self {
            server: Server::new(),
            an: Client::new("an", Mem::new(), 500, 500),
            binh: Client::new("binh", Mem::new(), 500, 500),
        };
        let collection = canonical(json!({ "kind": "collection", "name": "Sách" }));
        team.an.disk.create(COLLECTION, None, 0, &collection);
        team.an.disk.create(
            FIRST,
            Some(COLLECTION),
            0,
            &request("Một", "https://a.test/1"),
        );
        team.an.disk.create(
            SECOND,
            Some(COLLECTION),
            1,
            &request("Hai", "https://a.test/2"),
        );
        team.an();
        team.binh();
        team
    }

    fn an(&mut self) {
        sync(&mut self.an, &mut self.server);
    }

    fn binh(&mut self) {
        sync(&mut self.binh, &mut self.server);
    }

    fn url(client: &mut Machine, id: &str) -> Value {
        client.disk.tree()[id].content["url"].clone()
    }

    fn set_url(client: &mut Machine, id: &str, url: &str) {
        let mut content = client.disk.tree()[id].content.clone();
        content.insert("url".into(), url.into());
        client.disk.edit(id, &content);
    }

    fn on_server(&self, id: &str) -> bool {
        self.server.all().iter().any(|r| r.id == id && !r.deleted)
    }
}

fn open(client: &Machine) -> Vec<Question> {
    let questions = client.engine.state().questions.values();
    let open = questions.filter(|asking| !asking.question.settled);
    open.map(|asking| asking.question.clone()).collect()
}

/// Bên xóa thấy chữ giống hệt bản nền, nhưng bên kia vừa chọn lại đúng bản đó.
fn an_item_picked_again_survives_its_deletion() {
    let mut team = Team::new();
    Team::set_url(&mut team.binh, FIRST, "https://b.test/x");
    team.binh();
    Team::set_url(&mut team.binh, FIRST, "https://a.test/1");
    team.binh();
    team.an.disk.remove(FIRST);
    team.an();
    team.binh();
    assert_eq!(Team::url(&mut team.binh, FIRST), "https://a.test/1");
    assert!(team.on_server(FIRST));
}

/// Bước tới khi máy sắp gửi một gói, chưa gửi.
fn until_pushing(client: &mut Machine, server: &mut Server) {
    for _ in 0..30 {
        if client.engine.state().outbox.is_some() {
            return;
        }
        client.step(server, Net::Fine).unwrap();
    }
    panic!("{} không đóng gói nào", client.name);
}

/// Hai máy cùng sửa địa chỉ của `id`, `binh` chưa đồng bộ.
fn clash(team: &mut Team, id: &str) {
    Team::set_url(&mut team.binh, id, "https://binh.test");
    Team::set_url(&mut team.an, id, "https://an.test");
    team.an();
}

/// Câu hỏi từng bị từ chối, nay được nhận, thì thôi là câu chỉ có ở máy này.
fn a_question_refused_once_becomes_shared_when_accepted() {
    let mut team = Team::new();
    team.server.grant("binh", COLLECTION, Can::See);
    team.binh();
    clash(&mut team, FIRST);
    team.binh();
    let question = open(&team.binh)[0].id.clone();
    assert!(
        team.server.questions().is_empty(),
        "chỉ xem thì không ghi được câu hỏi"
    );
    // Chỗ đụng lại xảy ra, và quyền được trả lại đúng lúc gói đang đi.
    team.binh
        .disk
        .saved
        .questions
        .get_mut(&question)
        .unwrap()
        .unsent = true;
    team.binh.reboot();
    until_pushing(&mut team.binh, &mut team.server);
    team.server.grant("binh", COLLECTION, Can::Write);
    team.binh.step(&mut team.server, Net::Fine).unwrap();
    assert!(!team.binh.engine.state().questions[&question].own);
}

/// Thứ đang chờ ghép mà cũ hơn bản sao lưu thì không hỏi lại: server có khi đã dọn dấu của nó.
fn a_held_removal_older_than_the_copy_is_not_asked_again() {
    let mut team = Team::new();
    team.binh.disk.spoil(FIRST);
    team.an.disk.remove(FIRST);
    team.an();
    team.binh();
    let copy = team.server.copy();
    Team::set_url(&mut team.an, SECOND, "https://a.test/moi");
    team.an();
    team.binh();
    team.server.put_back(&copy);
    let asked = (0..10).find_map(|_| {
        if let Step::Call(Call::At(at)) = team.binh.engine.next_step() {
            return Some(at.ids);
        }
        team.binh.step(&mut team.server, Net::Fine).unwrap();
        None
    });
    assert_eq!(asked, Some(vec![SECOND.to_owned()]));
}

/// Kéo lại từ đầu thì bỏ dấu quyền ngay, kẻo quyền đổi lại giữa lúc đang ghi mà không ai hay.
fn the_old_view_is_dropped_before_pulling_again() {
    let mut team = Team::new();
    team.server.grant("binh", COLLECTION, Can::See);
    team.binh.step(&mut team.server, Net::Fine).unwrap();
    assert_eq!(team.binh.engine.state().view, "");
}

/// Quyền đổi giữa lúc gói đang đi thì dấu cũ không còn đúng, dù không việc nào bị từ chối.
fn a_view_that_changed_under_a_push_is_dropped() {
    let mut team = Team::new();
    Team::set_url(&mut team.binh, FIRST, "https://binh.test");
    until_pushing(&mut team.binh, &mut team.server);
    team.server.grant("binh", "khac", Can::See);
    team.binh.step(&mut team.server, Net::Fine).unwrap();
    assert_eq!(team.binh.engine.state().view, "");
}

/// Câu hỏi kéo về nằm xuống cùng lúc với ý định ghi, trước khi file đầu tiên mang bản thắng tạm.
fn a_pulled_question_is_kept_before_any_file_is_written() {
    let mut team = Team::new();
    Team::set_url(&mut team.an, FIRST, "https://an.test");
    Team::set_url(&mut team.binh, FIRST, "https://binh.test");
    team.binh();
    team.an();
    team.binh.disk.set_fuse(Some(0));
    let crashed = (0..10).any(|_| team.binh.step(&mut team.server, Net::Fine).is_err());
    assert!(crashed);
    assert_eq!(team.binh.disk.saved.questions.len(), 1);
}

/// Câu hỏi không đi trước nội dung nó nói tới khi gói đã đầy.
fn a_question_waits_for_the_next_pack() {
    let mut team = Team::new();
    team.binh.engine.pack = 1;
    clash(&mut team, SECOND);
    Team::set_url(&mut team.binh, FIRST, "https://binh.test/truoc");
    until_pushing(&mut team.binh, &mut team.server);
    let push = team.binh.engine.state().outbox.clone().unwrap();
    assert_eq!((push.ops.len(), push.ops[0].id.as_str()), (1, FIRST));
    assert_eq!(push.questions, []);
}

/// Nội dung chưa đi được vì folder cha đang hỏng thì câu hỏi cũng chờ.
fn a_question_waits_for_a_folder_that_cannot_go_yet() {
    let mut team = Team::new();
    clash(&mut team, FIRST);
    let folder = canonical(json!({ "kind": "folder", "name": "Mới" }));
    team.binh.disk.create("f-1", Some(COLLECTION), 2, &folder);
    team.binh.disk.relocate(FIRST, Some("f-1"), 0);
    team.binh.disk.spoil("f-1");
    team.binh();
    assert_eq!(open(&team.binh).len(), 1);
    assert!(team.server.questions().is_empty());
}

/// Câu hỏi nói về nội dung đi cùng gói, mà nội dung không vào được thì câu hỏi cũng chưa vào.
fn a_question_waits_for_its_content() {
    let mut team = Team::new();
    let base = team.an.engine.state().base[FIRST].clone();
    let epoch = team.server.chain().last().unwrap().id.clone();
    let mine = request("Một", "https://an.test");
    let push = Push {
        id: "goi-cu".into(),
        epoch,
        atomic: false,
        ops: vec![Op {
            id: FIRST.into(),
            kind: "request".into(),
            base_content: Some(base.content_rev - 1),
            base_place: None,
            content: Some(mine.clone()),
            place: None,
            delete: false,
        }],
        questions: vec![Question {
            id: "q-1".into(),
            item: FIRST.into(),
            fields: vec!["url".into()],
            mine: mine.clone(),
            theirs: base.content.clone(),
            seq: 0,
            settled: false,
            on: 0,
        }],
    };
    let Reply::Fine(answer) = team.server.push("an", &push) else {
        panic!("server phải trả lời");
    };
    assert_eq!(answer.questions, [Asked::Later]);
    assert!(team.server.questions().is_empty());
}

/// Tắt giữa lúc ghi: file đã ghi xong nhận bản nền ngay lúc mở, trước khi người dùng sửa thêm.
fn files_written_before_a_crash_are_adopted_at_once() {
    let mut team = Team::new();
    Team::set_url(&mut team.an, FIRST, "https://a.test/mot");
    Team::set_url(&mut team.an, SECOND, "https://a.test/hai");
    team.an();
    team.binh.disk.set_fuse(Some(1));
    let crashed = (0..10).any(|_| team.binh.step(&mut team.server, Net::Fine).is_err());
    assert!(crashed);
    team.binh.disk.set_fuse(None);
    team.binh.reboot();
    let written: BTreeSet<&str> = ([FIRST, SECOND].into_iter())
        .filter(|id| Team::url(&mut team.binh, id) != format!("https://a.test/{}", &id[2..]))
        .collect();
    let edited = *written.first().expect("một file đã ghi xong");
    Team::set_url(&mut team.binh, edited, "https://binh.test/sau");
    team.binh();
    assert_eq!(open(&team.binh), [], "bị hỏi về chữ của chính mình");
    team.an();
    assert_eq!(Team::url(&mut team.an, edited), "https://binh.test/sau");
}

/// Kéo lại từ đầu mà không còn thấy thì cất đi, không coi là đã xóa.
fn losing_sight_of_a_collection_removes_nothing_on_the_server() {
    let mut team = Team::new();
    let other = canonical(json!({ "kind": "collection", "name": "Khác" }));
    team.an.disk.create("c-2", None, 1, &other);
    team.an();
    team.binh();
    team.server.grant("binh", COLLECTION, Can::Nothing);
    team.binh();
    assert!(!team.binh.disk.tree().contains_key(FIRST));
    assert!(team.binh.disk.aside().contains("https://a.test/1"));
    assert!(team.on_server(FIRST));
}

/// Máy vắng lâu đã quên hẳn một phần tử, mà bản sao lưu được chép đè lên thì còn nó.
fn an_item_forgotten_here_comes_back_with_the_old_copy() {
    let mut team = Team::new();
    let copy = team.server.copy();
    team.an.disk.remove(FIRST);
    team.an();
    team.server.forget_deleted(team.server.seq());
    team.binh();
    assert!(!team.binh.disk.tree().contains_key(FIRST));
    team.server.put_back(&copy);
    team.binh();
    assert!(
        team.binh.disk.tree().contains_key(FIRST),
        "không nhận lại phần tử server còn"
    );
}

/// Khách không tạo được collection. Kéo request vào collection tự tạo thì request về chỗ cũ, kẻo từ
/// đó sửa gì trong nó cũng không tới được ai.
fn a_move_into_a_collection_that_may_not_be_made_is_taken_back() {
    let mut team = Team::new();
    team.server.grant("binh", COLLECTION, Can::Write);
    team.binh();
    let own = canonical(json!({ "kind": "collection", "name": "Riêng" }));
    team.binh.disk.create("c-9", None, 1, &own);
    team.binh.disk.relocate(FIRST, Some("c-9"), 0);
    team.binh();
    let place = |client: &mut Machine| client.disk.tree()[FIRST].place.parent.clone();
    assert_eq!(place(&mut team.binh).as_deref(), Some(COLLECTION));
    assert!(
        team.binh.disk.tree().contains_key("c-9"),
        "mất collection riêng"
    );
    Team::set_url(&mut team.binh, FIRST, "https://binh.test");
    team.binh();
    team.an();
    assert_eq!(Team::url(&mut team.an, FIRST), "https://binh.test");
}

/// Phần tử to hơn cả một gói đứng đầu hàng không được giữ chân những thứ đứng sau: báo xong là
/// mọi thứ gửi được đã lên.
#[test]
fn an_item_too_big_to_send_does_not_hold_back_the_rest() {
    let mut team = Team::new();
    let huge = canonical(json!({
        "kind": "request",
        "name": "Quá lớn",
        "description": "x".repeat(9 * 1024 * 1024),
    }));
    team.an.disk.create("a-lon", Some(COLLECTION), 2, &huge);
    let small = request("Nhỏ", "https://a.test/nho");
    team.an.disk.create("z-nho", Some(COLLECTION), 3, &small);
    team.an();
    assert!(team.on_server("z-nho"));
    assert!(!team.on_server("a-lon"));
}

pub fn all() -> [(&'static str, fn()); 13] {
    [
        ("picked again", an_item_picked_again_survives_its_deletion),
        (
            "refused then accepted",
            a_question_refused_once_becomes_shared_when_accepted,
        ),
        (
            "held removal",
            a_held_removal_older_than_the_copy_is_not_asked_again,
        ),
        ("waits for content", a_question_waits_for_its_content),
        (
            "adopted at once",
            files_written_before_a_crash_are_adopted_at_once,
        ),
        (
            "lost sight",
            losing_sight_of_a_collection_removes_nothing_on_the_server,
        ),
        (
            "forgotten then restored",
            an_item_forgotten_here_comes_back_with_the_old_copy,
        ),
        (
            "view dropped on resync",
            the_old_view_is_dropped_before_pulling_again,
        ),
        (
            "view dropped on push",
            a_view_that_changed_under_a_push_is_dropped,
        ),
        (
            "question kept first",
            a_pulled_question_is_kept_before_any_file_is_written,
        ),
        (
            "question waits for pack",
            a_question_waits_for_the_next_pack,
        ),
        (
            "question waits for folder",
            a_question_waits_for_a_folder_that_cannot_go_yet,
        ),
        (
            "moved into what may not be made",
            a_move_into_a_collection_that_may_not_be_made_is_taken_back,
        ),
    ]
}

#[test]
fn each_hand_written_case_holds() {
    for (name, case) in all() {
        println!("{name}");
        case();
    }
}

/// Luật của máy khách, rồi hai luật của server mà lớp bọc bỏ được. Luật còn lại của server do test
/// của `s1post-server` canh.
const RULES: [&str; 14] = [
    "an-la-xoa",
    "xoa-chu",
    "nhan-muon",
    "dau",
    "dau-doi",
    "cau-rieng",
    "cho-ghep",
    "lui-khong-keo",
    "tra-loi-cu",
    "hoi-sau",
    "goi-chia",
    "cho-du",
    "doi",
    "moc-don",
];

/// Bỏ luật nào thì phải có một tình huống hay một chuỗi đỏ. Luật không ai canh là luật sẽ có người
/// gọn mất.
#[test]
fn every_rule_has_someone_watching_it() {
    let mut unwatched = vec![];
    for rule in RULES {
        break_rule(Some(rule));
        let cases = all();
        let by_hand = cases
            .iter()
            .find(|(_, case)| std::panic::catch_unwind(case).is_err());
        let found = by_hand.map(|(name, _)| (*name).to_owned()).or_else(|| {
            (1..=600u64).find_map(|seed| {
                let kind = ["none", "back", "rights", "both"][seed as usize % 4];
                let failed = one(seed, &Setup::named(kind), None).is_err();
                failed.then(|| format!("{kind}:{seed}"))
            })
        });
        break_rule(None);
        println!("{rule}: {found:?}");
        if found.is_none() {
            unwatched.push(rule);
        }
    }
    assert_eq!(unwatched, Vec::<&str>::new());
}
