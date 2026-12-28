//! JSONPaths held in a variable, for example from a data source, so only readable at run time.

use super::Checks;
use crate::legacy::script::literal;

impl Checks<'_> {
    /// `path` still holds `{{variable}}`. An empty path is skipped, since that data row checks nothing there.
    pub(super) fn json_late(&mut self, kind: &str, path: &str, expected: &str, wildcards: bool) {
        let value = self.script.as_text("found");
        let same = match wildcards {
            true => format!("match({})", self.script.wildcard("wanted")),
            false => "eql(wanted)".to_owned(),
        };
        let check = match kind {
            "JsonPath Existence Match" => format!(
                "const wanted = {} !== 'false';\n        const title = `${{wanted ? 'Has' : 'No'}} ${{path}}`;\n        \
                 const check = (found) => pm.expect(found !== undefined).to.eql(wanted);",
                literal(expected)
            ),
            _ => format!(
                "let wanted = {};\n        \
                 try {{ if (/^\\s*[[{{]/.test(wanted)) wanted = JSON.stringify(JSON.parse(wanted)); }} catch {{}}\n        \
                 const title = `${{path}} is ${{wanted}}`;\n        \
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
            if (/[*?()]|\.\./.test(path)) throw new Error("only paths like $.a.b[0] are supported");
            const json = pm.response.json();
            check(path === "$" ? json : require("lodash").get(json, path.replace(/^\$\.?/, "")));
        }});
    }}
}}"#,
            path = serde_json::Value::String(path.to_owned()),
        ));
    }
}
