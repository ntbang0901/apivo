//! A two-request workspace and the `s1post monitor` commands run in it.
#![allow(dead_code)]

use std::fs;

use super::{Place, Ran};

pub fn workspace() -> Place {
    let place = Place::new();
    let put = |name: &str, text: &str| {
        let path = place.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    put("kho/s1post.yaml", "s1post: 1\nid: w1\nname: Cửa hàng\n");
    put(
        "kho/collections/don-hang/collection.yaml",
        "id: c1\nname: Đơn hàng\n",
    );
    for (order, id, name) in [(1, "r1", "Tạo đơn"), (2, "r2", "Xem đơn")] {
        put(
            &format!("kho/collections/don-hang/{id}.yaml"),
            &format!(
                "id: {id}\nname: {name}\norder: {order}\nmethod: GET\nurl: '{}'\nscripts:\n  afterResponse: \"console.log('trả lời', pm.response.code, {{ id: '{id}' }}); pm.test('tạo được', () => pm.response.to.have.status(200));\"\n",
                place.server.url(&format!("/{id}"))
            ),
        );
    }
    place
}

pub fn command(place: &Place, args: &[&str]) -> Ran {
    let mut command = place.command(&["monitor"]);
    command
        .args(args)
        .current_dir(place.path("kho"))
        .env("S1POST_BACKGROUND", place.path("nen"));
    command.output().unwrap().into()
}
