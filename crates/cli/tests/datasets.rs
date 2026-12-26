//! Dữ liệu của các vòng lấy từ view của dataset.

mod support;

use std::fs;

use serde_json::json;

use support::Place;

fn put(place: &Place, name: &str, text: &str) {
    let path = place.path(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Một workspace có một request, một dataset và một cách chạy lấy dữ liệu từ view của nó.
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
    assert!(said.contains("không trả về dòng nào"), "{said}");
    let said = data("Khách hàng", "lạ");
    assert!(said.contains("không có view nào tên lạ"), "{said}");
    let said = data("Kho", "Theo thành phố");
    assert!(said.contains("không có dataset nào tên Kho"), "{said}");
    let said = ran(&["--iteration-data-dataset", "Khách hàng"]);
    assert!(said.contains("--iteration-data-view"), "{said}");

    // Dataset kéo từ Git về không được tự đọc file ngoài thư mục làm việc.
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
