//! JSONPath nằm trong biến, ví dụ lấy từ data source, nên chỉ đọc được lúc chạy.

use super::Checks;
use crate::legacy::script::literal;

impl Checks<'_> {
    /// `path` còn `{{biến}}`. Đường dẫn trống thì bỏ qua, vì dòng dữ liệu không kiểm chỗ đó.
    pub(super) fn json_late(&mut self, kind: &str, path: &str, expected: &str, wildcards: bool) {
        let value = self.script.as_text("found");
        let same = match wildcards {
            true => format!("match({})", self.script.wildcard("wanted")),
            false => "eql(wanted)".to_owned(),
        };
        let check = match kind {
            "JsonPath Existence Match" => format!(
                "const wanted = {} !== 'false';\n        const title = `${{wanted ? 'Có' : 'Không có'}} ${{path}}`;\n        \
                 const check = (found) => pm.expect(found !== undefined).to.eql(wanted);",
                literal(expected)
            ),
            _ => format!(
                "let wanted = {};\n        \
                 try {{ if (/^\\s*[[{{]/.test(wanted)) wanted = JSON.stringify(JSON.parse(wanted)); }} catch {{}}\n        \
                 const title = `${{path}} là ${{wanted}}`;\n        \
                 const check = (found) => pm.expect({value}).to.{same};",
                literal(expected)
            ),
        };
        self.script.line(format!(
            r#"{{
    const path = pm.variables.replaceIn({path}).trim();
    if (path && !path.startsWith("{{{{")) {{
        {check}
        pm.test(title, () => {{
            if (/[*?()]|\.\./.test(path)) throw new Error("app chỉ đọc được đường dẫn dạng $.a.b[0]");
            const json = pm.response.json();
            check(path === "$" ? json : require("lodash").get(json, path.replace(/^\$\.?/, "")));
        }});
    }}
}}"#,
            path = serde_json::Value::String(path.to_owned()),
        ));
    }
}
