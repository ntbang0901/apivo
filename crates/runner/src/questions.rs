use std::{
    cell::{Cell, RefCell},
    collections::{BTreeSet, HashMap, HashSet},
};

use s1post_core::{Auth, Scope, Scopes};
use s1post_dynamic::expression::{Question, Resend};
use s1post_model::Collection;
use serde_json::json;

use crate::{
    called::{called_by, chooses_while_running},
    files::FileAccess,
    fill::carrier,
    options::RunOptions,
    plan::{self, Plan, PlanError, Selection},
    responses::pick,
    settings::SavedProxy,
    tokens::{LOGIN_REQUEST, aws_profile_of, needs_person},
    variables::Variables,
    vault::Taken,
};

/// What is known about a run before anything is sent.
#[derive(Debug, Default)]
pub struct Ahead {
    /// Questions to ask, one per name, in the order met. Includes those inside used variables and in
    /// requests sent on behalf.
    pub questions: Vec<Question>,
    /// IDs of requests that will be sent, including those sent for a response or a login.
    pub requests: Vec<String>,
    /// Vault items these requests use, scripts not included.
    pub vault: BTreeSet<String>,
    /// Names of requests that need someone to sign in through the browser for a token.
    pub logins: Vec<String>,
    /// Profiles in `~/.aws` they take keys from.
    pub aws_profiles: BTreeSet<String>,
    /// A script picks a request while it runs, so `requests` may not list everything.
    pub chooses_later: bool,
}

/// What outside the collection the look-ahead needs.
pub struct Outside<'a> {
    pub files: &'a FileAccess,
    /// A usable token already exists for this auth, so its login request is not needed.
    pub is_logged_in: &'a dyn Fn(&Auth) -> bool,
    /// The collection holding this request and its ID, from an ID, a name, or `name #start-of-ID`.
    /// `None` skips it: sending reports the error in the right place.
    pub find: &'a dyn Fn(&str) -> Option<(Collection, String)>,
    /// This request, by ID or by what the user wrote, already has a response fresh enough for
    /// `$response`, so it does not have to be sent again.
    pub has_answer: &'a dyn Fn(&str, Resend) -> bool,
}

/// Questions to ask before running a collection on its own.
pub fn questions(
    collection: &Collection,
    options: &RunOptions,
    files: &FileAccess,
) -> Result<Vec<Question>, PlanError> {
    let outside = Outside {
        files,
        is_logged_in: &|_| false,
        find: &|_| None,
        has_answer: &|_, _| false,
    };
    Ok(ahead(collection, options, &outside)?.questions)
}

pub fn ahead(
    collection: &Collection,
    options: &RunOptions,
    outside: &Outside<'_>,
) -> Result<Ahead, PlanError> {
    let mut found = Ahead::default();
    let mut elsewhere = found.read(collection, options, outside)?;
    let mut looked = HashSet::new();
    while let Some(key) = elsewhere.pop() {
        if !looked.insert(key.clone()) {
            continue;
        }
        let Some((collection, id)) = (outside.find)(&key) else {
            continue;
        };
        if found.requests.contains(&id) {
            continue;
        }
        // A request sent on behalf does not see the current iteration's data row.
        let options = RunOptions {
            environment: options.environment.clone(),
            globals: options.globals.clone(),
            answers: options.answers.clone(),
            names: options.names.clone(),
            selection: Selection::Only(vec![id]),
            ignore_saved_proxy: options.ignore_saved_proxy,
            ..RunOptions::default()
        };
        elsewhere.extend(found.read(&collection, &options, outside)?);
    }
    Ok(found)
}

impl Ahead {
    /// Returns the requests outside this collection it needs, by the name or ID the user wrote.
    fn read(
        &mut self,
        collection: &Collection,
        options: &RunOptions,
        outside: &Outside<'_>,
    ) -> Result<Vec<String>, PlanError> {
        let plan = Plan::new(collection);
        let (mut order, _) = plan::select(&plan, &options.selection)?;
        if !options.picks.is_empty() {
            let picked = options.picks.iter().flat_map(|pick| &pick.items);
            let picked: HashSet<&String> = picked.collect();
            order.retain(|at| picked.contains(&plan.steps[*at].info.id));
        }
        let scopes = Scopes {
            data: options.data.at(0, options.beyond).unwrap_or_default(),
            environment: options.environment.clone(),
            globals: options.globals.clone(),
            collection: Scope {
                values: collection.variables.clone(),
                ..Scope::default()
            },
            ..Scopes::default()
        };
        let ignores_proxy = options.ignore_saved_proxy;
        let nothing = HashMap::new();
        let taken = Taken::default();
        let mut elsewhere = vec![];
        let all: Vec<usize> = (0..plan.steps.len()).collect();
        let mut at = 0;
        while at < order.len() {
            let step = &plan.steps[order[at]];
            at += 1;
            // Collection runs skip non-HTTP items, so they need nothing.
            if step.call.is_some() && !options.asks_calls {
                continue;
            }
            self.requests.push(step.info.id.clone());
            let mut scripts = step.scripts.iter();
            self.chooses_later |= scripts.any(|one| chooses_while_running(&one.source));
            // A request a script runs by name starts in the middle of the script, which cannot stop to ask.
            let called = step.scripts.iter().flat_map(|one| called_by(&one.source));
            for name in called {
                let found = plan::find_next(&plan.steps, &all, name);
                if let Some(target) = found.filter(|target| !order.contains(target)) {
                    order.push(target);
                }
            }
            let mut def = step.request.clone();
            if def.auth.is_none() {
                def.auth.clone_from(&step.inherited_auth);
            }
            if let Some(call) = &step.call {
                let mut texts = json!([call.doc, call.raw]);
                def.headers.extend(carrier(&mut texts).headers);
            }
            // Every request, token requests included, goes through the saved proxy, so ask its questions too.
            if let Some(proxy) = SavedProxy::read(&step.settings).filter(|_| !ignores_proxy) {
                def.headers.extend(proxy.fields());
            }
            let variables = Variables {
                scopes: &scopes,
                environment: &nothing,
                files: outside.files,
                answers: &options.answers,
                responses: &HashMap::new(),
                vault: Some(&taken),
                names: &options.names,
                defaults: false,
                found: RefCell::default(),
                depth: Cell::default(),
                touched: Cell::default(),
            };
            let filled = variables.fill(&def, |_| true);
            for wanted in filled.wanted {
                if wanted.resend == Resend::Never {
                    continue;
                }
                match pick(&wanted.request, plan.steps.iter().map(|step| &*step.info)) {
                    Ok(Some(target))
                        if !order.contains(&target)
                            && !(outside.has_answer)(
                                &plan.steps[target].info.id,
                                wanted.resend,
                            ) =>
                    {
                        order.push(target);
                    }
                    Ok(None) if !(outside.has_answer)(&wanted.request, wanted.resend) => {
                        elsewhere.push(wanted.request);
                    }
                    _ => {}
                }
            }
            if let Some(auth) = &filled.def.auth {
                self.aws_profiles.extend(aws_profile_of(auth));
                if needs_person(auth) && !self.logins.contains(&step.info.name) {
                    self.logins.push(step.info.name.clone());
                }
                let login = auth.text("request").filter(|_| auth.kind == LOGIN_REQUEST);
                if let Some(login) = login.filter(|_| !(outside.is_logged_in)(auth)) {
                    let login = login.trim();
                    match plan.steps.iter().position(|step| step.info.id == login) {
                        Some(target) if !order.contains(&target) => order.push(target),
                        Some(_) => {}
                        None => elsewhere.push(login.to_owned()),
                    }
                }
            }
            self.vault.extend(filled.items);
            for name in filled.unanswered {
                let question = filled.questions.iter().find(|one| one.name == name);
                let is_new = !self.questions.iter().any(|old| old.name == name);
                self.questions.extend(question.filter(|_| is_new).cloned());
            }
        }
        Ok(elsewhere)
    }
}
