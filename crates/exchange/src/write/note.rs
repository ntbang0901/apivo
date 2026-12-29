//! Messages about what does not go into the file, or goes differently. The UI builds its sentence from the code and
//! placeholders so it can be translated; `text` is the sentence for places without a UI.

use s1post_core::APP_NAME;
use serde::Serialize;
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "code", rename_all = "camelCase")]
pub enum OmissionNote {
    /// A whole item is left out; `kind` is the type name as the user reads it.
    ItemNotWritten {
        kind: String,
    },
    Broken {
        path: String,
        why: String,
    },
    InheritsFrom {
        base: String,
    },
    EnvironmentLook,
    EnvironmentDescription,
    Status {
        status: String,
    },
    SavedRuns {
        names: String,
    },
    AttachedEnvironments,
    SharedHeaders,
    OwnProxy,
    /// Concerns the whole workspace, not one item.
    HeaderPresets {
        names: String,
    },
    Tags {
        names: String,
    },
    UnknownKeys {
        names: String,
    },
    OwnSyntax {
        names: String,
    },
    VaultInText {
        names: String,
    },
    VaultPointers {
        names: String,
    },
    /// An auth type Postman cannot run; `reason` is a sentence about it.
    PostmanAuth {
        kind: String,
        reason: String,
    },
    Link,
    LinkOutside,
    SavedBodies {
        count: u32,
    },
    Baseline,
    /// The old URL handling is selected: Postman does not record this choice in its files.
    OldUrlRules,
    Attachment {
        path: String,
    },
    AuthNotWritten {
        kind: String,
    },
    AwsNeedsVsCode,
    RestClientSkipsEnvFiles,
    RequestScripts,
    SharedScripts,
    /// The check table of a request, and of a collection or folder.
    RequestChecks,
    SharedChecks,
    ReaderMayNotKnow {
        names: String,
    },
    ExamplesNotWritten,
    BodyMarks,
    /// A file kept inside that is not text.
    BinaryPart {
        name: String,
    },
    /// Auth through a request outside what is exported.
    LoginOutside,
    EnvironmentsOutside,
    /// gRPC definition files are in the workspace, not in the exported file.
    ProtoFiles {
        names: String,
    },
}

impl OmissionNote {
    pub fn text(&self) -> String {
        match self {
            Self::ItemNotWritten { kind } => {
                format!("this is {kind}, which this format cannot hold, so it is left out")
            }
            Self::Broken { path, why } => {
                format!("a file with errors is left out of the export: {path} ({why})")
            }
            Self::InheritsFrom { base } => format!(
                "takes variables from “{base}”: the file holds all of them, but later changes to “{base}” do not reach it"
            ),
            Self::EnvironmentLook => "the color and the production environment mark are not exported".into(),
            Self::EnvironmentDescription => "the environment description is not exported".into(),
            Self::Status { status } => format!("the status “{status}” is not exported"),
            Self::SavedRuns { names } => format!("run configurations are not exported: {names}"),
            Self::AttachedEnvironments => {
                "the list of linked environments is not exported, so pick the environment yourself in the other app"
                    .into()
            }
            Self::SharedHeaders => {
                "headers set here are written into each request inside, because \
                Postman has no shared place for them"
                    .into()
            }
            Self::OwnProxy => "its own proxy is not exported, so set it again in the other app".into(),
            Self::HeaderPresets { names } => format!("header presets are not exported: {names}"),
            Self::Tags { names } => format!("tags are not exported: {names}"),
            Self::UnknownKeys { names } => format!("keys you added to the file by hand are not exported: {names}"),
            Self::OwnSyntax { names } => {
                format!("only {APP_NAME} understands {names}; other apps send it as written")
            }
            Self::VaultInText { names } => format!(
                "Postman cannot read the {APP_NAME} vault: {names} become empty secret variables \
                 named “vault-…”; fill in their values"
            ),
            Self::VaultPointers { names } => {
                format!("variables that point into the {APP_NAME} vault are left empty; fill in \
                         their values: {names}")
            }
            Self::PostmanAuth { kind, reason } => match kind.as_str() {
                "loginRequest" => format!("{reason}. The file says there is no auth"),
                _ => reason.clone(),
            },
            Self::Link => "the link to the original request is not exported; the file holds the full \
                           request".into(),
            Self::LinkOutside => {
                "the link is not exported because the original request is not in the file; the file holds the full request"
                    .into()
            }
            Self::SavedBodies { count } => {
                format!("only the selected body is exported; other saved bodies left behind: {count}")
            }
            Self::Baseline => {
                "Postman has no comparison baseline, so the baseline example becomes an ordinary one".into()
            }
            Self::OldUrlRules => {
                "Postman files cannot record legacy URL encoding, so Postman sends the request \
                 with standard encoding"
                    .into()
            }
            Self::Attachment { path } => format!(
                "only the path “{path}” of the attached file is written; its content is not in the \
                 export"
            ),
            Self::AuthNotWritten { kind } => format!(
                "the “{kind}” auth type cannot be written to a .http file, so the request is written without it"
            ),
            Self::AwsNeedsVsCode => "only the VS Code REST Client can sign AWS auth".into(),
            Self::RestClientSkipsEnvFiles => {
                "VS Code REST Client does not read http-client.env.json; to send with it, copy the \
                 variables from here into the rest-client.environmentVariables setting"
                    .into()
            }
            Self::RequestScripts => {
                "scripts cannot run in a .http file; they are only written as comments".into()
            }
            Self::SharedScripts => "shared scripts here are not written to the .http file".into(),
            Self::RequestChecks => {
                "checks cannot run in a .http file; they are only written as comments"
                    .into()
            }
            Self::SharedChecks => "shared checks here are not written to the .http file".into(),
            Self::ReaderMayNotKnow { names } => {
                format!("a .http file reader may not understand {names}")
            }
            Self::ExamplesNotWritten => "saved examples are not written to the .http file".into(),
            Self::BodyMarks => {
                "the body has lines starting with ###, “< ” or “> ”, which a .http file reader takes to mean something else"
                    .into()
            }
            Self::BinaryPart { name } => format!(
                "the file “{name}” kept inside the request cannot be written into a .http file; \
                 put it next to the .http file"
            ),
            Self::LoginOutside => {
                "the login request used by the auth here is not in the file; choose one again \
                 after importing into another workspace"
                    .into()
            }
            Self::EnvironmentsOutside => {
                "an environment this collection refers to is not in the file; choose one again \
                 after importing into another workspace"
                    .into()
            }
            Self::ProtoFiles { names } => {
                format!("gRPC definition files are not in the export; copy them separately: \
                         {names}")
            }
        }
    }
}
