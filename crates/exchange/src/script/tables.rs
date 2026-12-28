//! Which name of the old app becomes which `pm.*` name. A trailing `(` renames only when it is a call; a leading `.`
//! is a method chained after an expression.

use super::Dialect;

#[derive(Clone, Copy)]
pub(super) enum To {
    /// Rename, keeping the call that follows.
    Name(&'static str),
    /// Replace the whole call. `$1`, `$2` are arguments, `$*` all of them, `$<1` turns `<<name>>` in the first
    /// argument into `{{name}}`.
    Call(&'static str),
    /// `x['k']` and `x.k` become `keyed` with `$1`; standing alone it becomes `whole`.
    Keyed {
        whole: &'static str,
        keyed: &'static str,
    },
    /// A response or request body: `member` when read further with `.` or `[`, else `bare`.
    Body {
        member: &'static str,
        bare: &'static str,
    },
    /// Where to store depends on the last argument, as in `tc.setVar(name, value, 'global')`.
    Scoped(&'static [(&'static str, &'static str)], &'static str),
    /// Rename the call only when nobody uses the result, since the two apps return different shapes.
    Statement(&'static str),
    /// Nothing equivalent yet.
    Missing,
}

pub(super) type Rules = &'static [(&'static str, To)];

/// Functions added at the top of the script when the translation needs them.
pub(super) const HELPERS: [(&str, &str); 4] = [
    (
        "sentBody",
        "const sentBody = () => {\n  try {\n    return JSON.parse(pm.request.body.raw);\n  } catch {\n    return pm.request.body.raw;\n  }\n};",
    ),
    (
        "readBody",
        "const readBody = () => {\n  try {\n    return pm.response.json();\n  } catch {\n    return pm.response.text();\n  }\n};",
    ),
    (
        "asText",
        "const asText = (value) => (typeof value === 'string' ? value : JSON.stringify(value));",
    ),
    (
        "thunderTest",
        "const thunderTest = (name, check) =>\n  pm.test(name, async () => {\n    const result = typeof check === 'function' ? await check() : check;\n    if (result !== undefined) pm.expect(result).to.be.ok;\n  });",
    ),
];

const JSON_BODY: To = To::Body {
    member: "pm.response.json()",
    bare: "readBody()",
};

const HEADERS: To = To::Keyed {
    whole: "pm.response.headers.toObject()",
    keyed: "pm.response.headers.get($1)",
};

const INSOMNIA: Rules = &[
    (
        "insomnia.baseEnvironment",
        To::Name("pm.collectionVariables"),
    ),
    ("insomnia.baseGlobals", To::Name("pm.globals")),
    ("insomnia.parentFolders", To::Missing),
    ("insomnia", To::Name("pm")),
];

const BRUNO: Rules = &[
    ("test(", To::Name("pm.test")),
    ("expect(", To::Name("pm.expect")),
    ("bru.getEnvVar(", To::Name("pm.environment.get")),
    ("bru.setEnvVar(", To::Call("pm.environment.set($1, $2)")),
    ("bru.hasEnvVar(", To::Name("pm.environment.has")),
    ("bru.deleteEnvVar(", To::Name("pm.environment.unset")),
    ("bru.getEnvName(", To::Call("pm.environment.name")),
    // Bruno's runtime variables survive between sends, which `pm.variables` cannot.
    ("bru.getVar(", To::Name("pm.variables.get")),
    ("bru.getAllVars(", To::Name("pm.variables.toObject")),
    ("bru.getAllEnvVars(", To::Name("pm.environment.toObject")),
    ("bru.deleteAllEnvVars(", To::Name("pm.environment.clear")),
    ("bru.getAllGlobalEnvVars(", To::Name("pm.globals.toObject")),
    ("bru.deleteAllGlobalEnvVars(", To::Name("pm.globals.clear")),
    (
        "bru.getAllCollectionVars(",
        To::Name("pm.collectionVariables.toObject"),
    ),
    ("bru.setVar(", To::Name("pm.collectionVariables.set")),
    ("bru.hasVar(", To::Name("pm.variables.has")),
    ("bru.deleteVar(", To::Name("pm.collectionVariables.unset")),
    (
        "bru.getCollectionVar(",
        To::Name("pm.collectionVariables.get"),
    ),
    (
        "bru.setCollectionVar(",
        To::Name("pm.collectionVariables.set"),
    ),
    (
        "bru.hasCollectionVar(",
        To::Name("pm.collectionVariables.has"),
    ),
    (
        "bru.deleteCollectionVar(",
        To::Name("pm.collectionVariables.unset"),
    ),
    ("bru.getFolderVar(", To::Name("pm.variables.get")),
    ("bru.getRequestVar(", To::Name("pm.variables.get")),
    ("bru.getProcessEnv(", To::Name("pm.variables.get")),
    (
        "process.env",
        To::Keyed {
            whole: "pm.variables.toObject()",
            keyed: "pm.variables.get($1)",
        },
    ),
    ("bru.getGlobalEnvVar(", To::Name("pm.globals.get")),
    ("bru.setGlobalEnvVar(", To::Name("pm.globals.set")),
    ("bru.hasGlobalEnvVar(", To::Name("pm.globals.has")),
    ("bru.deleteGlobalEnvVar(", To::Name("pm.globals.unset")),
    ("bru.interpolate(", To::Name("pm.variables.replaceIn")),
    (
        "bru.setNextRequest(",
        To::Name("pm.execution.setNextRequest"),
    ),
    (
        "bru.runner.setNextRequest(",
        To::Name("pm.execution.setNextRequest"),
    ),
    (
        "bru.runner.skipRequest(",
        To::Name("pm.execution.skipRequest"),
    ),
    (
        "bru.runner.stopExecution(",
        To::Call("pm.execution.setNextRequest(null)"),
    ),
    (
        "bru.runner.iterationData.get(",
        To::Name("pm.iterationData.get"),
    ),
    (
        "bru.runner.iterationData.has(",
        To::Name("pm.iterationData.has"),
    ),
    (
        "bru.sleep(",
        To::Call("new Promise((done) => setTimeout(done, $1))"),
    ),
    ("bru.sendRequest(", To::Missing),
    ("bru.runRequest(", To::Statement("pm.execution.runRequest")),
    ("bru.cookies.get(", To::Name("pm.cookies.get")),
    ("bru.cookies.has(", To::Name("pm.cookies.has")),
    ("req.getUrl(", To::Call("pm.request.url.toString()")),
    ("req.url", To::Call("pm.request.url.toString()")),
    ("req.setUrl(", To::Name("pm.request.url.update")),
    ("req.getMethod(", To::Call("pm.request.method")),
    ("req.method", To::Name("pm.request.method")),
    ("req.setMethod(", To::Call("pm.request.method = $1")),
    ("req.getName(", To::Call("pm.info.requestName")),
    ("req.getHeader(", To::Name("pm.request.headers.get")),
    (
        "req.setHeader(",
        To::Call("pm.request.headers.upsert({ key: $1, value: $2 })"),
    ),
    ("req.deleteHeader(", To::Name("pm.request.headers.remove")),
    ("req.getHeaders(", To::Call("pm.request.headers.toObject()")),
    (
        "req.getBody(",
        To::Body {
            member: "JSON.parse(pm.request.body.raw)",
            bare: "sentBody()",
        },
    ),
    (
        "req.body",
        To::Body {
            member: "JSON.parse(pm.request.body.raw)",
            bare: "sentBody()",
        },
    ),
    (
        "req.setBody(",
        To::Call("pm.request.body.update({ mode: 'raw', raw: asText($1) })"),
    ),
    ("res.status", To::Name("pm.response.code")),
    ("res.getStatus(", To::Call("pm.response.code")),
    ("res.statusText", To::Name("pm.response.status")),
    ("res.getStatusText(", To::Call("pm.response.status")),
    ("res.responseTime", To::Name("pm.response.responseTime")),
    ("res.getResponseTime(", To::Call("pm.response.responseTime")),
    ("res.getSize(", To::Call("pm.response.size()")),
    ("res.headers", HEADERS),
    (
        "res.getHeaders(",
        To::Call("pm.response.headers.toObject()"),
    ),
    ("res.getHeader(", To::Name("pm.response.headers.get")),
    ("res.body", JSON_BODY),
    ("res.getBody(", JSON_BODY),
];

const HOPPSCOTCH: Rules = &[
    (".toBe(", To::Name("to.equal")),
    (".toBeType(", To::Name("to.be.a")),
    (".toHaveLength(", To::Name("to.have.lengthOf")),
    (".toInclude(", To::Name("to.include")),
    (".toHaveStatus(", To::Name("to.equal")),
    (".toBeLevel2xx(", To::Call("to.be.within(200, 299)")),
    (".toBeLevel3xx(", To::Call("to.be.within(300, 399)")),
    (".toBeLevel4xx(", To::Call("to.be.within(400, 499)")),
    (".toBeLevel5xx(", To::Call("to.be.within(500, 599)")),
    ("pw.test(", To::Name("pm.test")),
    ("pw.expect(", To::Name("pm.expect")),
    ("pw.response.status", To::Name("pm.response.code")),
    ("pw.response.body", JSON_BODY),
    ("pw.response.headers", To::Call("pm.response.headers.all()")),
    ("pw.env.get(", To::Name("pm.variables.get")),
    (
        "pw.env.getResolve(",
        To::Call("pm.variables.replaceIn(pm.variables.get($1))"),
    ),
    ("pw.env.set(", To::Name("pm.environment.set")),
    ("pw.env.unset(", To::Name("pm.environment.unset")),
    ("pw.env.resolve(", To::Call("pm.variables.replaceIn($<1)")),
    ("hopp.test(", To::Name("pm.test")),
    ("hopp.expect(", To::Name("pm.expect")),
    ("hopp.env.get(", To::Name("pm.variables.get")),
    ("hopp.env.set(", To::Name("pm.environment.set")),
    ("hopp.env.delete(", To::Name("pm.environment.unset")),
    ("hopp.env.active.get(", To::Name("pm.environment.get")),
    ("hopp.env.active.set(", To::Name("pm.environment.set")),
    ("hopp.env.active.delete(", To::Name("pm.environment.unset")),
    ("hopp.env.global.get(", To::Name("pm.globals.get")),
    ("hopp.env.global.set(", To::Name("pm.globals.set")),
    ("hopp.env.global.delete(", To::Name("pm.globals.unset")),
    ("hopp.response.statusCode", To::Name("pm.response.code")),
    ("hopp.response.statusText", To::Name("pm.response.status")),
    ("hopp.response.reason", To::Name("pm.response.status")),
    (
        "hopp.response.responseTime",
        To::Name("pm.response.responseTime"),
    ),
    ("hopp.env.getRaw(", To::Name("pm.variables.get")),
    ("hopp.request.variables.get(", To::Name("pm.variables.get")),
    ("hopp.request.variables.set(", To::Name("pm.variables.set")),
    ("hopp.response.body.asJSON(", To::Name("pm.response.json")),
    ("hopp.response.body.asText(", To::Name("pm.response.text")),
    (
        "hopp.response.headers",
        To::Call("pm.response.headers.all()"),
    ),
    ("hopp.request.url", To::Call("pm.request.url.toString()")),
    ("hopp.request.method", To::Name("pm.request.method")),
    (
        "hopp.request.setHeader(",
        To::Call("pm.request.headers.upsert({ key: $1, value: $2 })"),
    ),
    (
        "hopp.request.removeHeader(",
        To::Name("pm.request.headers.remove"),
    ),
    ("hopp.request.setUrl(", To::Name("pm.request.url.update")),
    (
        "hopp.request.setMethod(",
        To::Call("pm.request.method = $1"),
    ),
    (
        "hopp.request.setParam(",
        To::Call("pm.request.url.query.upsert({ key: $1, value: $2 })"),
    ),
    (
        "hopp.request.removeParam(",
        To::Name("pm.request.url.query.remove"),
    ),
];

const THUNDER: Rules = &[
    ("expect(", To::Name("pm.expect")),
    ("tc.test(", To::Name("thunderTest")),
    ("tc.getVar(", To::Name("pm.variables.get")),
    (
        "tc.setVar(",
        To::Scoped(
            &[
                ("request", "pm.variables.set"),
                ("global", "pm.globals.set"),
                ("local", "pm.collectionVariables.set"),
            ],
            "pm.environment.set",
        ),
    ),
    ("tc.replaceVars(", To::Name("pm.variables.replaceIn")),
    (
        "tc.delay(",
        To::Call("new Promise((done) => setTimeout(done, $1))"),
    ),
    ("tc.runRequest(", To::Name("pm.execution.runRequest")),
    ("tc.skipRequest(", To::Name("pm.execution.skipRequest")),
    ("tc.request.id", To::Name("pm.info.requestId")),
    ("tc.request.name", To::Name("pm.info.requestName")),
    ("tc.request.body.raw", To::Name("pm.request.body.raw")),
    ("tc.response.status", To::Name("pm.response.code")),
    ("tc.response.time", To::Name("pm.response.responseTime")),
    ("tc.response.size", To::Call("pm.response.size().body")),
    ("tc.response.json", JSON_BODY),
    ("tc.response.text", To::Call("pm.response.text()")),
    (
        "tc.response.contentType",
        To::Call("pm.response.headers.get('Content-Type')"),
    ),
    (
        "tc.response.getHeader(",
        To::Name("pm.response.headers.get"),
    ),
    ("tc.response.headers", To::Call("pm.response.headers.all()")),
    ("tc.request.method", To::Name("pm.request.method")),
    (
        "tc.request.url.getParam(",
        To::Name("pm.request.url.query.get"),
    ),
    ("tc.request.url", To::Call("pm.request.url.toString()")),
    ("tc.request.getHeader(", To::Name("pm.request.headers.get")),
    (
        "tc.request.setHeader(",
        To::Call("pm.request.headers.upsert({ key: $1, value: $2 })"),
    ),
    ("tc.info.requestName", To::Name("pm.info.requestName")),
    ("tc.info.environmentName", To::Name("pm.environment.name")),
    ("tc.info.currentIteration", To::Name("pm.info.iteration")),
    (
        "tc.info.totalIterations",
        To::Name("pm.info.iterationCount"),
    ),
];

const JETBRAINS: Rules = &[
    ("client.test(", To::Name("pm.test")),
    ("client.assert(", To::Call("pm.expect($1, $2).to.be.ok")),
    ("client.log(", To::Name("console.log")),
    ("client.global.set(", To::Name("pm.globals.set")),
    ("client.global.get(", To::Name("pm.globals.get")),
    ("client.global.clear(", To::Name("pm.globals.unset")),
    ("client.global.clearAll(", To::Name("pm.globals.clear")),
    ("response.status", To::Name("pm.response.code")),
    ("response.body", JSON_BODY),
    (
        "response.headers.valueOf(",
        To::Name("pm.response.headers.get"),
    ),
    (
        "response.headers.valuesOf(",
        To::Call(
            "pm.response.headers.filter((each) => each.key.toLowerCase() === String($1).toLowerCase()).map((each) => each.value)",
        ),
    ),
    (
        "response.contentType.mimeType",
        To::Call("(pm.response.headers.get('Content-Type') || '').split(';')[0].trim()"),
    ),
    ("request.variables.set(", To::Name("pm.variables.set")),
    ("request.variables.get(", To::Name("pm.variables.get")),
    ("request.environment.get(", To::Name("pm.environment.get")),
    ("request.url.getRaw(", To::Call("pm.request.url.toString()")),
    (
        "request.url.tryGetSubstituted(",
        To::Call("pm.variables.replaceIn(pm.request.url.toString())"),
    ),
    ("request.body.getRaw(", To::Call("pm.request.body.raw")),
    ("request.method", To::Name("pm.request.method")),
];

impl Dialect {
    pub(super) fn rules(self) -> Rules {
        match self {
            Self::Insomnia => INSOMNIA,
            Self::Bruno => BRUNO,
            Self::Hoppscotch => HOPPSCOTCH,
            Self::Thunder => THUNDER,
            Self::JetBrains => JETBRAINS,
        }
    }

    /// Root names only the old app has. Any left after translation must be reported.
    pub(super) fn roots(self) -> &'static [&'static str] {
        match self {
            Self::Insomnia => &["insomnia"],
            Self::Bruno => &["bru", "req", "res"],
            Self::Hoppscotch => &["pw", "hopp"],
            Self::Thunder => &["tc"],
            Self::JetBrains => &["client", "request", "response", "$random"],
        }
    }
}
