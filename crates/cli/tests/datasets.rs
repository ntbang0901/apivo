//! Iteration data taken from a dataset view.

mod support;

use std::fs;

use s1post_testkit::Reply;
use serde_json::json;

use support::Place;

fn put(place: &Place, name: &str, text: &str) {
    let path = place.path(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A workspace with a request, a dataset and a run configuration taking its data from a view.
fn workspace() -> Place {
    let place = Place::new();
    put(&place, "s1post.yaml", "s1post: 1\nid: w1\nname: Cửa hàng\n");
    put(
        &place,
        "collections/don/collection.yaml",
        "id: c1\nname: Đơn\nvariables:\n  - name: base\n    value: BASE\nruns:\n  - name: Theo khách\n    rows:\n      dataset: d1\n      view: Theo thành phố\n      params: ['{{thanhPho}}']\n    beyond: loop\n    iterations: 3\n"
            .replace("BASE", &place.server.url(""))
            .as_str(),
    );
    put(
        &place,
        "collections/don/goi.yaml",
        "id: r1\nname: Gọi\nmethod: GET\nurl: '{{base}}/khach?ma={{ma}}&ten={{ten}}'\n",
    );
    put(
        &place,
        "environments/thu.yaml",
        "id: e1\nname: Thử\nvariables:\n  - name: thanhPho\n    value: Huế\n",
    );
    put(
        &place,
        "datasets/khach.yaml",
        "kind: dataset\nid: d1\nname: Khách hàng\nsources:\n  - id: s1\n    name: khach\n    kind: file\n    path: datasets/files/khach.csv\nviews:\n  - id: v1\n    name: Theo thành phố\n    query: SELECT ma, ten FROM khach WHERE thanh_pho = ? ORDER BY ma\n",
    );
    put(
        &place,
        "datasets/files/khach.csv",
        "ma,ten,thanh_pho\n007,An,Huế\n008,Bình,Huế\n009,Chi,Đà Nẵng\n",
    );
    place
}

fn sent(place: &Place) -> Vec<String> {
    let requests = place.server.requests();
    requests.iter().map(|one| one.target().to_owned()).collect()
}

const RUN: [&str; 4] = ["run", "collections/don", "-e", "environments/thu.yaml"];

#[test]
fn each_iteration_takes_one_row_of_the_view_and_the_end_is_handled_as_asked() {
    for (end, last) in [("last", "/khach?ma=008"), ("loop", "/khach?ma=007")] {
        let place = workspace();
        let flags = [
            "--iteration-data-dataset",
            "khách hàng",
            "--iteration-data-view",
            "Theo thành phố",
            "--iteration-data-param",
            "{{thanhPho}}",
            "-n",
            "3",
            "--when-rows-end",
            end,
        ];
        place.s1post(&[&RUN[..], &flags].concat()).exits(0);
        let sent = sent(&place);
        assert_eq!(sent.len(), 3, "{end}: {sent:?}");
        assert!(sent[0].starts_with("/khach?ma=007&ten=An"), "{sent:?}");
        assert!(sent[1].starts_with("/khach?ma=008"), "{sent:?}");
        assert!(sent[2].starts_with(last), "{end}: {sent:?}");
    }
}

#[test]
fn a_parameter_may_start_with_a_dash() {
    let place = workspace();
    let flags = [
        "--iteration-data-dataset",
        "khách hàng",
        "--iteration-data-view",
        "Theo thành phố",
        "--iteration-data-param",
        "-5",
    ];
    let ran = place.s1post(&[&RUN[..], &flags].concat());
    // No matching row sends nothing, but the value has to reach the view.
    assert!(ran.err.contains("returned no rows"), "{ran:?}");
}

#[test]
fn stop_runs_no_more_iterations_than_there_are_rows() {
    let place = workspace();
    let flags = [
        "--iteration-data-dataset",
        "datasets/khach.yaml",
        "--iteration-data-view",
        "khach",
        "-n",
        "9",
        "--when-rows-end",
        "stop",
    ];
    place.s1post(&[&RUN[..], &flags].concat()).exits(0);
    assert_eq!(sent(&place).len(), 3);
}

#[test]
fn a_saved_run_brings_its_view_and_typed_flags_win() {
    let place = workspace();
    let args = [&RUN[..], &["--run", "Theo khách"]].concat();
    place.s1post(&args).exits(0);
    let first = sent(&place);
    assert_eq!(first.len(), 3, "{first:?}");
    assert!(first[2].starts_with("/khach?ma=007"), "{first:?}");

    let place = workspace();
    let args = [&args[..], &["--when-rows-end", "stop"]].concat();
    place.s1post(&args).exits(0);
    assert_eq!(sent(&place).len(), 2);
}

#[test]
fn a_dataset_file_outside_a_workspace_reads_paths_beside_it() {
    let place = Place::new();
    place.collection(json!([{"name": "Gọi", "request": {"url": "{{base}}/x?ma={{ma}}"}}]));
    put(
        &place,
        "du-lieu/khach.yaml",
        "kind: dataset\nname: Khách\nsources:\n  - name: khach\n    path: khach.csv\n",
    );
    put(&place, "du-lieu/khach.csv", "ma\n1\n2\n");
    let flags = [
        "run",
        "c.json",
        "--iteration-data-dataset",
        "du-lieu/khach.yaml",
        "--iteration-data-view",
        "khach",
    ];
    place.s1post(&flags).exits(0);
    assert_eq!(sent(&place), ["/x?ma=1", "/x?ma=2"]);
}

#[test]
fn what_cannot_be_used_stops_before_anything_is_sent() {
    let place = workspace();
    let ran = |flags: &[&str]| place.s1post(&[&RUN[..], flags].concat()).exits(2).err;
    let data = |dataset: &str, view: &str| {
        ran(&[
            "--iteration-data-dataset",
            dataset,
            "--iteration-data-view",
            view,
            "--iteration-data-param",
            "Vinh",
        ])
    };
    let said = data("Khách hàng", "Theo thành phố");
    assert!(said.contains("returned no rows"), "{said}");
    let said = data("Khách hàng", "lạ");
    assert!(said.contains("has no view named lạ"), "{said}");
    let said = data("Kho", "Theo thành phố");
    assert!(said.contains("no dataset is named Kho"), "{said}");
    let said = ran(&["--iteration-data-dataset", "Khách hàng"]);
    assert!(said.contains("--iteration-data-view"), "{said}");

    // A dataset pulled from Git must not read files outside the working folder.
    put(
        &place,
        "datasets/khach.yaml",
        "kind: dataset\nid: d1\nname: Khách hàng\nsources:\n  - name: khach\n    path: /etc/hosts\n",
    );
    let said = ran(&[
        "--iteration-data-dataset",
        "Khách hàng",
        "--iteration-data-view",
        "khach",
    ]);
    assert!(said.contains("/etc/hosts"), "{said}");
    assert!(sent(&place).is_empty());
}

/// The script runs the checks; any failure makes the command exit with 1.
fn script(source: &str) -> serde_json::Value {
    let lines: Vec<&str> = source.lines().collect();
    json!([{
        "name": "Gọi",
        "request": {"url": "{{base}}/x?ten=An"},
        "event": [{"listen": "test", "script": {"exec": lines}}],
    }])
}

#[test]
fn scripts_ask_datasets_and_read_large_results_in_parts() {
    let place = workspace();
    let many: String = (1..=1200).map(|at| format!("{at}\n")).collect();
    put(&place, "datasets/files/so.csv", &format!("so\n{many}"));
    put(
        &place,
        "datasets/so.yaml",
        "kind: dataset\nid: d2\nname: Số\nsources:\n  - name: so\n    path: datasets/files/so.csv\n",
    );
    place.collection(script(
        r#"pm.environment.set('thanhPho', 'Huế');
const khach = pm.datasets('khách hàng');
const view = await khach.executeView('Theo thành phố', ['{{thanhPho}}'.replace('{{thanhPho}}', 'Huế')]);
const rows = await view.toArray();
pm.test('view', () => pm.expect(rows.map((row) => row.ma)).to.eql(['007', '008']));
const query = await khach.executeQuery('SELECT ma FROM khach WHERE ten = ?', [pm.request.url.query.get('ten')]);
for await (const row of query.rows) pm.test('tham số', () => pm.expect(row.ma).to.eql('007'));
const so = await pm.datasets('d2').executeQuery('SELECT * FROM so');
let count = 0;
let total = 0;
for await (const row of so.rows) {
  count += 1;
  total += row.so;
}
pm.test('mọi dòng', () => pm.expect([count, total]).to.eql([1200, 720600]));
const early = await pm.datasets('Số').executeView('so');
for await (const row of early.rows) if (row.so === 3) break;
pm.test('cột', () => pm.expect(early.columns).to.eql(['so']));
const refused = async (call, words) => {
  try {
    await call();
    pm.test(words, () => pm.expect.fail('phải báo lỗi'));
  } catch (error) {
    pm.test(words, () => pm.expect(error.message).to.include(words));
  }
};
await refused(() => pm.datasets('Kho').executeQuery('SELECT 1'), 'no dataset is named Kho');
await refused(() => khach.executeQuery('DELETE FROM khach'), 'read-only');
await refused(() => khach.executeQuery('SELECT 1', [{}]), 'parameters may only be');
await refused(() => khach.executeQuery("SELECT {{thanhPho}}"), 'does not replace variables');
await refused(() => khach.executeQuery('SELECT 1', [], { source: 'khach' }), 'this source is a file');"#,
    ));
    let ran = place.s1post(&["run", "c.json"]).exits(0);
    let checks = [
        "view",
        "tham số",
        "mọi dòng",
        "cột",
        "no dataset is named Kho",
        "read-only",
        "parameters may only be",
        "does not replace variables",
        "this source is a file",
        // The query shows up in the console.
        "Khách hàng: SELECT ma, ten FROM khach WHERE thanh_pho = ? ORDER BY ma → 2 rows",
    ];
    for check in checks {
        assert!(ran.out.contains(check), "{check}: {}", ran.out);
    }
}

#[test]
fn send_with_a_dataset_file_shows_only_that_file_to_the_script() {
    let place = workspace();
    let source = r#"pm.test('thấy', async () => {
  const rows = await (await pm.datasets('Khách hàng').executeView('khach')).toArray();
  pm.expect(rows).to.have.length(3);
});
pm.test('không thấy', async () => {
  await pm.datasets('Số').executeQuery('SELECT 1').then(
    () => pm.expect.fail('phải báo lỗi'),
    (error) => pm.expect(error.message).to.include('--dataset'),
  );
});"#;
    place.collection(script(source));
    put(
        &place,
        "datasets/so.yaml",
        "kind: dataset\nid: d2\nname: Số\n",
    );
    let url = place.server.url("/x");
    put(&place, "sau.js", source);
    let args = [
        "send",
        &url,
        "--script-after",
        "sau.js",
        "--dataset",
        "datasets/khach.yaml",
    ];
    let ran = place.s1post(&args).exits(0);
    assert!(ran.err.contains("không thấy"), "{ran:?}");
}

#[test]
fn a_dataset_source_or_view_name_stands_for_its_id() {
    let place = workspace();
    let source = r#"const found = pm.variables.replaceIn('{{Khách hàng}} {{khach}} {{Khách hàng/Theo thành phố}} {{lạ}}');
pm.test('ID', () => pm.expect(found).to.eql('d1 s1 v1 {{lạ}}'));"#;
    let mut items = script(source);
    items[0]["request"]["url"] =
        json!("{{base}}/x?d={{Khách hàng}}&v={{Theo thành phố}}&b={{base}}");
    place.collection(items);
    let ran = place.s1post(&["run", "c.json"]).exits(0);
    assert!(ran.out.contains("ID"), "{}", ran.out);
    let sent = sent(&place);
    assert!(sent[0].starts_with("/x?d=d1&v=v1&b=http"), "{sent:?}");
}

#[test]
fn a_request_sent_along_from_another_collection_sees_the_same_datasets() {
    let place = workspace();
    let reply = json!({ "token": "vao-duoc-roi" });
    place.server.reply("/vao?ma=007", Reply::json(&reply));
    put(
        &place,
        "collections/tai-khoan/collection.yaml",
        "id: c2\nname: Tài khoản\n",
    );
    put(
        &place,
        "collections/tai-khoan/vao.yaml",
        &format!(
            "id: r9\nname: Vào\nmethod: GET\nurl: '{}/vao?ma={{{{ma}}}}'\nscripts:\n  beforeRequest: |\n    const rows = await (await pm.datasets('Khách hàng').executeView('khach')).toArray();\n    pm.variables.set('ma', rows[0].ma);\n",
            place.server.url("")
        ),
    );
    put(
        &place,
        "collections/don/goi.yaml",
        "id: r1\nname: Gọi\nmethod: GET\nurl: '{{base}}/khach'\nheaders:\n  - name: X-Token\n    value: \"{{$response('Vào', '$.token', 'auto')}}\"\n",
    );
    let ran = place.s1post(&RUN).exits(0);
    let requests = place.server.requests();
    let asked = requests.iter().find(|one| one.target() == "/khach");
    assert_eq!(
        asked.and_then(|one| one.header("X-Token")),
        Some("vao-duoc-roi"),
        "{}",
        ran.out
    );
}
