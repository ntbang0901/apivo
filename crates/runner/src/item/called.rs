//! Non-HTTP items: substitute, get a token as a request does, then hand over to that type's [`Caller`].

use std::sync::Arc;

use s1post_http::SendError;
use s1post_model::{CallDef, RequestDef};

use super::{Resolved, Work};
use crate::{
    Items,
    call::{Call, CallError, Fill},
    event::{ItemOutcome, Reveal},
    fill::{carrier, put_back},
    tokens::{Authorized, Caller},
    vault::VaultSecret,
};

impl Work<'_> {
    pub(super) async fn call(&mut self, call: &CallDef) -> ItemOutcome {
        let callers = &self.session.callers;
        let caller = callers.iter().find(|one| one.kind() == call.kind).cloned();
        let Some(caller) = caller.filter(|_| !self.session.preview) else {
            self.warn(format!(
                "skipped request {}: collection runs and the command line cannot call this type yet",
                title(&call.kind)
            ));
            return ItemOutcome::Skipped;
        };
        let prepared = match Box::pin(self.prepare(call)).await {
            Ok(prepared) => prepared,
            Err(reason) => return ItemOutcome::NotSent(reason),
        };
        match caller.call(prepared).await {
            Ok(answer) => {
                for note in &answer.notes {
                    self.warn(note.clone());
                }
                ItemOutcome::Called(Arc::new(answer))
            }
            Err(CallError::NotSent(reason)) => ItemOutcome::NotSent(reason),
            Err(CallError::Failed(error)) => ItemOutcome::Failed(Arc::new(SendError {
                error,
                hops: vec![],
            })),
        }
    }

    async fn prepare(&mut self, call: &CallDef) -> Result<Call, String> {
        let mut settings = self.session.request_settings(&self.step.settings);
        Box::pin(self.route(&mut settings)).await?;
        let mut def = self.step.request.clone();
        let inherits = def.auth.is_none();
        if inherits {
            def.auth.clone_from(&self.step.inherited_auth);
        }
        // Every string of the document travels with the headers to be substituted in one pass.
        let mut doc = call.doc.clone();
        let own = def.headers.len();
        def.headers.extend(carrier(&mut doc).headers);
        let Resolved {
            mut filled,
            login,
            carried,
        } = self.resolve(&def, &settings).await?;
        let strings = filled.def.headers.split_off(own);
        self.show(&filled.def, None);
        let def = self.accept(filled)?;
        put_back(
            &mut doc,
            RequestDef {
                headers: strings,
                ..RequestDef::default()
            },
        );
        let mut items: Vec<VaultSecret> = login.items.clone();
        items.extend(carried.iter().map(|one| one.secret().clone()));
        items.extend(self.session.released.found_in(&def));
        let authorizing = Caller {
            item: &self.step.info,
            turn: &self.turn,
            options: &settings.send,
            inherits,
            secrets: &login,
        };
        let authorizing = self
            .session
            .authorize(def.auth.clone(), authorizing, &mut self.scopes);
        let Authorized { auth, .. } = Box::pin(authorizing)
            .await
            .map_err(|error| error.to_string())?;
        // The caller does the signing, so login secrets must be masked from here on.
        if let Some(auth) = &auth {
            self.session.listener.reveal(Reveal::Login(auth));
        }
        let headers = def.headers.iter().filter(|header| !header.disabled);
        Ok(Call {
            doc,
            raw: call.raw.clone(),
            url: def.url.text(),
            headers: headers
                .map(|header| {
                    let value = header.value.clone().unwrap_or_default();
                    (header.key.clone(), value)
                })
                .collect(),
            auth,
            client: self.session.tools.client.clone(),
            options: settings.send,
            gate: Items::new(items),
            fill: Fill {
                session: self.session.clone(),
                step: self.step.info.index,
                turn: self.turn.clone(),
                scopes: self.scopes.clone(),
            },
            viewer: self.session.viewer.clone().filter(|_| self.turn.depth == 0),
        })
    }
}

fn title(kind: &str) -> &str {
    match kind {
        "grpc" => "gRPC",
        other => other,
    }
}
