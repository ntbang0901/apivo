mod common;

use common::{NOW, ask, exec, grant, key, world};
use s1post_access::{Access, Act, Gift, On};

fn check(cases: &[(&str, &str, Act, On, &str)]) {
    let db = world();
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|&(what, key, act, on, want)| {
            let got = ask(&db, key, act, on);
            (got != want).then(|| format!("{what}: {got}, cần {want}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Vai trò trên workspace.
#[test]
fn roles_on_a_workspace() {
    check(&[
        (
            "Developer xem request ở workspace cả team",
            "em",
            Act::Read,
            On::Item("chung", "r1"),
            "được",
        ),
        (
            "Developer sửa request đó",
            "em",
            Act::Edit,
            On::Item("chung", "r1"),
            "403",
        ),
        (
            "Editor sửa",
            "chi",
            Act::Edit,
            On::Item("chung", "r1"),
            "được",
        ),
        (
            "Editor đổi cài đặt workspace",
            "chi",
            Act::Settings,
            On::Workspace("chung"),
            "403",
        ),
        (
            "Workspace Admin thêm người",
            "dung",
            Act::Members,
            On::Workspace("chung"),
            "được",
        ),
        (
            "Developer xem workspace kín cùng team",
            "em",
            Act::Read,
            On::Item("kin", "c1"),
            "404",
        ),
        (
            "ID không có",
            "em",
            Act::Read,
            On::Item("kin", "khong-co"),
            "404",
        ),
        (
            "Người team khác",
            "tm",
            Act::Read,
            On::Item("chung", "r1"),
            "404",
        ),
    ]);
}

/// Vai trò trên từng phần tử.
#[test]
fn roles_on_single_items() {
    check(&[
        (
            "Viewer có Editor riêng ở c1 sửa request nằm sâu trong c1",
            "giang",
            Act::Edit,
            On::Item("chung", "r1"),
            "được",
        ),
        (
            "Người đó sửa collection bên cạnh",
            "giang",
            Act::Edit,
            On::Item("chung", "c2"),
            "403",
        ),
        (
            "Người đó tạo collection mới trong workspace",
            "giang",
            Act::Create,
            On::Workspace("chung"),
            "403",
        ),
        (
            "Editor c1 ở workspace chung, mở c1 trùng ID ở workspace kín",
            "giang",
            Act::Read,
            On::Item("kin", "c1"),
            "404",
        ),
        (
            "Qua group: sửa mock",
            "nhieu",
            Act::Edit,
            On::Item("chung", "m1"),
            "được",
        ),
        (
            "Qua group thứ hai: tạm dừng monitor",
            "nhieu",
            Act::Edit,
            On::Item("chung", "mon1"),
            "được",
        ),
        (
            "Qua group: spec không được cấp",
            "nhieu",
            Act::Edit,
            On::Item("chung", "s1"),
            "403",
        ),
        (
            "Group manager sửa thành viên group của mình",
            "hoa",
            Act::Groups,
            On::Crowd("g-qa"),
            "được",
        ),
        (
            "Group manager sửa group khác",
            "hoa",
            Act::Groups,
            On::Crowd("g-dev"),
            "403",
        ),
        (
            "Runner của flow chạy được",
            "flow",
            Act::Run,
            On::Item("chung", "fl1"),
            "được",
        ),
        (
            "Runner của flow không đọc được nội dung",
            "flow",
            Act::Read,
            On::Item("chung", "fl1"),
            "403",
        ),
        (
            "Quản lý một folder của danh mục riêng",
            "net",
            Act::Catalog,
            On::Item("kin", "nf"),
            "được",
        ),
        (
            "Người đó với phần còn lại của workspace",
            "net",
            Act::Read,
            On::Item("kin", "c9"),
            "404",
        ),
    ]);
}

/// Quản trị.
#[test]
fn administration() {
    check(&[
        (
            "Super Admin đọc workspace kín",
            "an",
            Act::Read,
            On::Item("kin", "c1"),
            "được",
        ),
        (
            "Admin của team thêm thành viên",
            "binh",
            Act::TeamMembers,
            On::Team("t1"),
            "được",
        ),
        (
            "Admin của team đọc workspace kín",
            "binh",
            Act::Read,
            On::Item("kin", "c1"),
            "404",
        ),
        (
            "Admin của team giao lại workspace kín khi chủ nghỉ",
            "binh",
            Act::Members,
            On::Workspace("kin"),
            "được",
        ),
        (
            "Admin team này với team khác",
            "binh",
            Act::TeamMembers,
            On::Team("t2"),
            "404",
        ),
        (
            "Organization Manager đọc workspace của team trong tổ chức",
            "om",
            Act::Edit,
            On::Item("kin", "c1"),
            "được",
        ),
        (
            "Organization Manager với team ngoài tổ chức",
            "om",
            Act::TeamMembers,
            On::Team("t3"),
            "404",
        ),
        (
            "Organization Manager đổi cài đặt server",
            "om",
            Act::ServerSettings,
            On::Server,
            "404",
        ),
        (
            "Team Manager t2 sửa kho",
            "tm",
            Act::Edit,
            On::Item("kho", "k1"),
            "được",
        ),
        (
            "Billing xem hóa đơn",
            "bill",
            Act::Billing,
            On::Team("t1"),
            "được",
        ),
        (
            "Billing thêm thành viên",
            "bill",
            Act::TeamMembers,
            On::Team("t1"),
            "403",
        ),
        (
            "Community Manager duyệt workspace công khai",
            "cm",
            Act::ApprovePublic,
            On::Workspace("mo"),
            "được",
        ),
        (
            "Community Manager sửa workspace kín",
            "cm",
            Act::Edit,
            On::Item("kin", "c1"),
            "404",
        ),
    ]);
}

/// Secret.
#[test]
fn secrets() {
    check(&[
        (
            "Workspace Editor đọc giá trị secret chung",
            "chi",
            Act::RevealSecret,
            On::Item("chung", "bi-mat"),
            "403",
        ),
        (
            "Người được chia: dùng",
            "hoa",
            Act::UseSecret,
            On::Item("chung", "bi-mat"),
            "được",
        ),
        (
            "Người được chia: xem giá trị",
            "hoa",
            Act::RevealSecret,
            On::Item("chung", "bi-mat"),
            "403",
        ),
        (
            "Security Manager xem giá trị",
            "sec",
            Act::RevealSecret,
            On::Item("chung", "bi-mat"),
            "được",
        ),
        (
            "Chủ secret riêng",
            "em",
            Act::RevealSecret,
            On::Item("chung", "rieng-em"),
            "được",
        ),
        (
            "Workspace công khai không kèm secret",
            "",
            Act::UseSecret,
            On::Item("mo", "xs"),
            "403",
        ),
    ]);
}

/// Khách, đối tác, người lạ.
#[test]
fn guests_partners_and_strangers() {
    check(&[
        (
            "Khách xem collection được mời",
            "khach",
            Act::Read,
            On::Item("chung", "r1"),
            "được",
        ),
        (
            "Khách xem collection bên cạnh",
            "khach",
            Act::Read,
            On::Item("chung", "r2"),
            "404",
        ),
        (
            "Khách xem workspace (tên, thành viên)",
            "khach",
            Act::See,
            On::Workspace("chung"),
            "404",
        ),
        (
            "Khách sửa",
            "khach",
            Act::Edit,
            On::Item("chung", "r1"),
            "403",
        ),
        (
            "Khách ở team đã cấm khách",
            "khach",
            Act::Read,
            On::Item("chat", "h1"),
            "404",
        ),
        (
            "Partner Editor sửa",
            "dt1",
            Act::Edit,
            On::Item("doitac", "p1"),
            "được",
        ),
        (
            "Partner Editor đưa monitor lên server",
            "dt1",
            Act::Deploy,
            On::Item("doitac", "p1"),
            "403",
        ),
        (
            "Partner xem workspace khác của team dù team được mở",
            "dt1",
            Act::Read,
            On::Item("chung", "r1"),
            "404",
        ),
        (
            "Partner Lead mời thêm người",
            "lead",
            Act::Members,
            On::Workspace("doitac"),
            "được",
        ),
        (
            "Developer thường tự vào Partner Workspace để 'cả team'",
            "em",
            Act::Read,
            On::Item("doitac", "p1"),
            "404",
        ),
        (
            "Partner Manager",
            "pm",
            Act::Members,
            On::Workspace("doitac"),
            "được",
        ),
        (
            "Người lạ đọc workspace công khai",
            "",
            Act::Read,
            On::Item("mo", "x1"),
            "được",
        ),
        (
            "Người lạ chạy request từ server",
            "",
            Act::Run,
            On::Item("mo", "x1"),
            "403",
        ),
        ("Người lạ sửa", "", Act::Edit, On::Item("mo", "x1"), "403"),
        (
            "Người lạ với workspace thường",
            "",
            Act::See,
            On::Workspace("chung"),
            "404",
        ),
    ]);
}

/// Khóa, tài khoản dịch vụ, người nghỉ việc.
#[test]
fn keys_service_accounts_and_leavers() {
    check(&[
        ("CI sửa", "k-ci", Act::Edit, On::Item("chung", "r1"), "được"),
        (
            "CI cùng tài khoản, khóa chỉ đọc",
            "k-ci-doc",
            Act::Edit,
            On::Item("chung", "r1"),
            "403",
        ),
        (
            "CI ra ngoài workspace của nó",
            "k-ci",
            Act::Read,
            On::Item("kin", "c1"),
            "404",
        ),
        (
            "Khóa chỉ đọc một collection",
            "k-link",
            Act::Read,
            On::Item("chung", "r1"),
            "được",
        ),
        (
            "Khóa đó đọc collection khác",
            "k-link",
            Act::Read,
            On::Item("chung", "c2"),
            "404",
        ),
        (
            "Khóa đó đọc c1 trùng ID ở workspace kín",
            "k-link",
            Act::Read,
            On::Item("kin", "c1"),
            "404",
        ),
        (
            "Khóa hẹp của Super Admin không mở rộng ra",
            "k-an-c1",
            Act::Read,
            On::Item("kin", "c1"),
            "404",
        ),
        (
            "Khóa hẹp của Super Admin không sửa được",
            "k-an-c1",
            Act::Edit,
            On::Item("chung", "c1"),
            "403",
        ),
        (
            "Khóa chỉ chạy",
            "k-chay",
            Act::Run,
            On::Item("chung", "r1"),
            "được",
        ),
        (
            "Khóa hết hạn",
            "k-het",
            Act::Read,
            On::Item("chung", "r1"),
            "401",
        ),
        (
            "Khóa có giới hạn bản này chưa biết",
            "k-la",
            Act::Read,
            On::Item("chung", "r1"),
            "404",
        ),
        (
            "Khóa có giới hạn không đọc được",
            "k-rac",
            Act::Read,
            On::Item("chung", "r1"),
            "401",
        ),
        (
            "Người đã nghỉ, phiên cũ",
            "nghi",
            Act::Read,
            On::Item("chung", "r1"),
            "401",
        ),
        (
            "Người bị khóa",
            "khoa",
            Act::Read,
            On::Item("chung", "r1"),
            "401",
        ),
        (
            "Vai trò có hạn đã hết",
            "het",
            Act::Read,
            On::Item("kin", "c1"),
            "404",
        ),
        (
            "Vai trò lạ trong bảng không cho gì",
            "chi",
            Act::Read,
            On::Item("chat", "h1"),
            "404",
        ),
    ]);
}

/// Quy định của team.
#[test]
fn team_rules() {
    check(&[
        (
            "Team đóng băng: đọc",
            "chi",
            Act::Read,
            On::Item("lanh", "l1"),
            "được",
        ),
        (
            "Team đóng băng: xuất dữ liệu ra",
            "chi",
            Act::Export,
            On::Item("lanh", "l1"),
            "được",
        ),
        (
            "Team đóng băng: sửa",
            "chi",
            Act::Edit,
            On::Item("lanh", "l1"),
            "403",
        ),
        (
            "Cấm xuất: Editor xuất",
            "dung",
            Act::Export,
            On::Item("chat", "h1"),
            "403",
        ),
        (
            "Quy định không đọc được thì theo bản chặt nhất",
            "giang",
            Act::Export,
            On::Item("hong", "z1"),
            "403",
        ),
    ]);
}

/// Robot của monitor.
#[test]
fn monitor_robots() {
    check(&[
        (
            "Robot đọc collection được giao",
            "k-robot",
            Act::Read,
            On::Item("chung", "r1"),
            "được",
        ),
        (
            "Robot đọc collection khác cùng workspace",
            "k-robot",
            Act::Read,
            On::Item("chung", "c2"),
            "404",
        ),
        (
            "Robot sửa",
            "k-robot",
            Act::Edit,
            On::Item("chung", "r1"),
            "403",
        ),
    ]);
}

#[test]
fn partners_of_different_companies_do_not_see_each_other() {
    let db = world();
    let access = Access { db: &db, now: NOW };
    let names = |key: &str| {
        let who = access.identify(key.as_bytes()).unwrap();
        let mut list: Vec<_> = access.people(&who, "doitac").unwrap().into_iter().collect();
        list.sort();
        list.join(",")
    };
    assert_eq!(names("dt1"), "dt1,dt2,lead");
    assert_eq!(names("dt3"), "dt3");
    assert_eq!(names("pm"), "dt1,dt2,dt3,lead");
}

#[test]
fn nobody_gives_more_than_they_have() {
    let db = world();
    let access = Access { db: &db, now: NOW };
    key(&db, "k-ci-ghi", "ci", r#"{"acts":"write"}"#, None);
    let cases = [
        (
            "Editor của c1 mời khách xem c1",
            "giang",
            "khach",
            "root",
            "chung",
            "c1",
            "viewer",
            None,
            "Ok(false)",
        ),
        (
            "Editor của c1 mời vào cả workspace",
            "giang",
            "em",
            "workspace",
            "chung",
            "",
            "editor",
            None,
            "Err(Denied(Forbidden))",
        ),
        (
            "Khách mời thêm khách",
            "khach",
            "em",
            "root",
            "chung",
            "c1",
            "viewer",
            None,
            "Err(Denied(Forbidden))",
        ),
        (
            "Partner Lead mời người công ty mình",
            "lead",
            "dt2",
            "workspace",
            "doitac",
            "",
            "partnerViewer",
            Some("acme"),
            "Ok(false)",
        ),
        (
            "Partner Lead mời dưới tên công ty khác",
            "lead",
            "dt3",
            "workspace",
            "doitac",
            "",
            "partnerViewer",
            Some("beta"),
            "Err(OtherParty)",
        ),
        (
            "Partner Lead cho quyền sửa, thứ mình không có",
            "lead",
            "lead",
            "workspace",
            "doitac",
            "",
            "partnerEditor",
            Some("acme"),
            "Err(MoreThanYours)",
        ),
        (
            "Partner Lead tự lên Workspace Admin",
            "lead",
            "lead",
            "workspace",
            "doitac",
            "",
            "admin",
            Some("acme"),
            "Err(MoreThanYours)",
        ),
        (
            "Cho vai trò đối tác trong workspace nội bộ",
            "dung",
            "dt1",
            "workspace",
            "chung",
            "",
            "partnerEditor",
            None,
            "Err(NoSuchRole)",
        ),
        (
            "Admin tự làm Security Manager",
            "binh",
            "binh",
            "team",
            "t1",
            "",
            "securityManager",
            None,
            "Err(Denied(Forbidden))",
        ),
        (
            "Admin tự làm Super Admin",
            "binh",
            "binh",
            "server",
            "",
            "",
            "superAdmin",
            None,
            "Err(Denied(Hidden))",
        ),
        (
            "Admin giao workspace kín cho người khác: được, có dấu riêng",
            "binh",
            "chi",
            "workspace",
            "kin",
            "",
            "admin",
            None,
            "Ok(true)",
        ),
        (
            "Khóa ghi của CI mời người",
            "k-ci-ghi",
            "em",
            "root",
            "chung",
            "c1",
            "editor",
            None,
            "Err(Denied(Forbidden))",
        ),
    ];
    for (what, from, holder, scope, place, root, role, party, want) in cases {
        let who = access.identify(from.as_bytes()).unwrap();
        let gift = Gift {
            holder,
            scope,
            place,
            root,
            role,
            party,
        };
        assert_eq!(format!("{:?}", access.give(&who, &gift)), want, "{what}");
    }
}

#[test]
fn only_session_and_api_keys_open_the_door() {
    let db = world();
    exec(&db, "UPDATE credential SET kind = 'reset' WHERE id = 'chi'");
    assert_eq!(ask(&db, "chi", Act::Read, On::Item("chung", "r1")), "401");
    exec(
        &db,
        "UPDATE credential SET kind = 'session', off_at = 1 WHERE id = 'chi'",
    );
    assert_eq!(ask(&db, "chi", Act::Read, On::Item("chung", "r1")), "401");
    exec(&db, "UPDATE credential SET off_at = NULL WHERE id = 'chi'");
    assert_eq!(ask(&db, "chi", Act::Read, On::Item("chung", "r1")), "được");
}

#[test]
fn a_key_with_an_unknown_limit_does_not_work() {
    let db = world();
    key(&db, "k-moi", "chi", r#"{"ipAllow":["10.0.0.1"]}"#, None);
    assert_eq!(ask(&db, "k-moi", Act::Read, On::Item("chung", "r1")), "401");
}

#[test]
fn only_the_super_admin_takes_backups_and_a_backup_key_does_nothing_else() {
    let db = world();
    key(&db, "k-sao", "an", r#"{"acts":"backup"}"#, None);
    assert_eq!(ask(&db, "k-sao", Act::Backup, On::Server), "được");
    assert_eq!(ask(&db, "k-sao", Act::Read, On::Item("chung", "r1")), "404");
    assert_eq!(ask(&db, "k-sao", Act::ServerSettings, On::Server), "404");
    for who in ["om", "tm", "binh", "dung"] {
        assert_ne!(ask(&db, who, Act::Backup, On::Server), "được", "{who}");
        assert_ne!(ask(&db, who, Act::Backup, On::Team("t1")), "được", "{who}");
    }
}

#[test]
fn entering_needs_the_workspace_or_one_top_level_item() {
    let db = world();
    let access = Access { db: &db, now: NOW };
    let enter = |key: &str, ws: &str| {
        let who = access.identify(key.as_bytes()).unwrap();
        access.enter(&who, ws).map(|pass| pass.whole())
    };
    assert_eq!(enter("chi", "chung"), Ok(true));
    // Khách chỉ có c1: vào được, nhưng không được coi là thấy cả workspace.
    assert_eq!(enter("khach", "chung"), Ok(false));
    assert!(enter("khach", "kin").is_err());
    // Collection bị xóa thì người chỉ có quyền trên nó vẫn vào được để nghe tin xóa.
    exec(
        &db,
        "UPDATE item SET deleted = 1 WHERE workspace = 'chung' AND id = 'c1'",
    );
    assert_eq!(enter("khach", "chung"), Ok(false));
    exec(
        &db,
        "UPDATE workspace SET removed_at = 1 WHERE id = 'chung'",
    );
    assert!(enter("chi", "chung").is_err());
    let who = access.identify(b"dung").unwrap();
    let back = access.check_removed::<s1post_access::need::Settings>(&who, "chung");
    assert!(back.is_ok());
}

#[test]
fn the_view_mark_follows_only_what_decides_this_person() {
    let db = world();
    let view = |who: &str| {
        let access = Access { db: &db, now: NOW };
        access.view(&access.identify(who.as_bytes()).unwrap(), "chung")
    };
    let before = view("giang");
    assert_eq!(before.len(), 16);
    // Thêm phần tử, hay đổi quyền ở workspace khác, thì không ai phải kéo lại từ đầu.
    common::item(&db, "chung", "c5", "collection", None, "c5");
    grant(&db, "giang", "workspace", "kin", "", "editor", None, None);
    assert_eq!(view("giang"), before);
    grant(&db, "giang", "root", "chung", "c2", "viewer", None, None);
    let after = view("giang");
    assert_ne!(after, before);
    exec(
        &db,
        "UPDATE team SET policy = '{\"blockExport\":true}' WHERE id = 't1'",
    );
    assert_ne!(view("giang"), after);
}

#[test]
fn a_child_key_is_never_wider_than_its_parent() {
    let limits = |json: &str| serde_json::from_str::<s1post_access::Limits>(json).unwrap();
    let narrower =
        |child: &str, parent: &str| s1post_access::narrower(&limits(child), &limits(parent));
    assert!(narrower(r#"{"acts":"read"}"#, "{}"));
    assert!(narrower(r#"{"acts":"run"}"#, r#"{"acts":"write"}"#));
    assert!(!narrower(r#"{"acts":"write"}"#, r#"{"acts":"run"}"#));
    assert!(!narrower("{}", r#"{"acts":"write"}"#));
    assert!(!narrower(r#"{"acts":"backup"}"#, r#"{"acts":"write"}"#));
    assert!(!narrower("{}", r#"{"workspace":"a"}"#));
    assert!(narrower(
        r#"{"workspace":"a","root":"c"}"#,
        r#"{"workspace":"a"}"#
    ));
    assert!(!narrower(r#"{"workspace":"b"}"#, r#"{"workspace":"a"}"#));
}
