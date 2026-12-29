//! What `run` and `send` share: read variables and cookies, then build the engine.

use std::{
    collections::HashMap,
    env,
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Context, Result, bail, ensure};
use apivo_cookies::Jar;
use apivo_core::{Scope, Variable};
use apivo_runner::{
    AwsSource, Event, FileAccess, Listener, Redactor, Reveal, Runner, RunnerConfig, Vault,
};

use crate::{
    args::{NetworkArgs, VariableArgs},
    dataset::Shelf,
    load::{self, Loader},
    masks::Masks,
    network, output,
    vault::MachineVault,
};

const LOGIN_HINT: &str = "The command line does not open a browser to sign in. Get the token elsewhere, set the \
request's accessToken to {{token}}, then pass the value of the token variable with --env-var";

pub struct Setup {
    /// Requests sent along run on the same engine, so they share cookies and tokens.
    pub runner: Arc<Runner>,
    pub loader: Loader,
    pub jar: Arc<Jar>,
    pub masks: Masks,
    pub vault: Arc<dyn Vault>,
    /// To read prompts inside the files a request sends.
    pub files: FileAccess,
    pub environment: Scope,
    pub globals: Scope,
    /// Values available through `{{env:NAME}}`.
    pub named: HashMap<String, String>,
    /// Cache and results of datasets.
    pub shelf: Shelf,
}

impl Setup {
    /// `typed_files` are files the user named, read even outside the working folder.
    pub async fn new(
        variables: &VariableArgs,
        network: &NetworkArgs,
        show_secrets: bool,
        typed_files: Vec<PathBuf>,
        kept_cookies: Option<Jar>,
    ) -> Result<Self> {
        let client = network::client(network)?;
        let vault_network = client.clone();
        let loader = Loader::new(client.clone(), !network.insecure);
        let mut redactor = if show_secrets {
            Redactor::off()
        } else {
            Redactor::new()
        };

        let mut loaded = vec![];
        for path in &variables.environment {
            loaded.push(loader.scope(path).await?);
        }
        let mut environment = load::merge(loaded);
        let mut globals = match &variables.globals {
            Some(path) => loader.scope(path).await?,
            None => Scope::default(),
        };
        let typed = [
            (&mut environment, &variables.env_var),
            (&mut globals, &variables.global_var),
        ];
        for (scope, pairs) in typed {
            for (name, value) in pairs {
                redactor.hide_named(name, value);
                load::put(scope, Variable::new(name, value.as_str()));
            }
        }

        let jar = Arc::new(match kept_cookies {
            Some(jar) => jar,
            None => jar(network)?,
        });
        let files = file_access(network, typed_files)?;
        let mut config = RunnerConfig::new(files.clone());
        config.client = client;
        config.jar = jar.clone();
        config.request_id_header = network.request_id_header.clone();
        let named = named_values(variables, &mut redactor)?;
        config.environment = named.clone();
        config.aws = aws(network)?;
        config.login_hint = Some(LOGIN_HINT);
        config.max_body = network.max_response_size.filter(|max| *max > 0);
        config.script_memory = network.script_memory;
        config.max_headers = network
            .max_header_size
            .filter(|max| *max > 0)
            .map(|max| usize::try_from(max).unwrap_or(usize::MAX));
        Ok(Self {
            runner: Arc::new(Runner::new(config)?),
            loader,
            jar,
            masks: Masks::new(redactor),
            vault: Arc::new(MachineVault::new(
                variables.allow_vault_scripts,
                vault_network,
            )),
            files,
            environment,
            globals,
            named,
            shelf: Shelf::new(),
        })
    }
}

/// Passes each event to every listener, in list order.
pub struct Everyone(pub Vec<Arc<dyn Listener>>);

impl Listener for Everyone {
    fn on(&self, event: &Event) {
        self.0.iter().for_each(|listener| listener.on(event));
    }

    fn reveal(&self, found: Reveal<'_>) {
        self.0.iter().for_each(|listener| listener.reveal(found));
    }
}

/// Values available through `{{env:NAME}}`. A `.env` file beats the machine's environment.
fn named_values(
    variables: &VariableArgs,
    redactor: &mut Redactor,
) -> Result<HashMap<String, String>> {
    let mut values = HashMap::new();
    if variables.system_env {
        let known = env::vars_os();
        values.extend(
            known.filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?))),
        );
        // A collection that can read this password could open the whole vault, and the two tokens open the store.
        let [current, earlier] = apivo_core::env_names("VAULT_PASSWORD");
        for name in [&current, &earlier] {
            values.remove(name);
        }
        for name in ["VAULT_TOKEN", "OP_SERVICE_ACCOUNT_TOKEN"] {
            values.remove(name);
        }
    }
    for path in &variables.env_file {
        values.extend(load::dotenv(path)?);
    }
    for (name, value) in &values {
        // The shell uses these two names for the current folder. Masking it would turn every path into ****.
        let is_folder = matches!(name.as_str(), "PWD" | "OLDPWD") && Path::new(value).is_absolute();
        if !is_folder {
            redactor.hide_named(name, value);
        }
    }
    Ok(values)
}

fn jar(network: &NetworkArgs) -> Result<Jar> {
    let Some(path) = &network.cookie_jar else {
        return Ok(Jar::default());
    };
    // With one file for reading and writing, it does not exist on the first run.
    let same = |other: &PathBuf| output::real(other) == output::real(path);
    let first_time = !path.exists() && network.export_cookie_jar.as_ref().is_some_and(same);
    if first_time {
        Ok(Jar::default())
    } else {
        load::jar(path)
    }
}

fn file_access(network: &NetworkArgs, typed_files: Vec<PathBuf>) -> Result<FileAccess> {
    let root = match &network.working_dir {
        Some(dir) if dir.is_dir() => dir.clone(),
        Some(dir) => bail!("folder {} not found", dir.display()),
        None => env::current_dir().context("cannot open the current folder")?,
    };
    let mut files = FileAccess::new(root);
    files.allow_outside = network.allow_outside_files;
    files.also = typed_files;
    Ok(files)
}

fn aws(network: &NetworkArgs) -> Result<Option<AwsSource>> {
    let profile = network.aws_profile.clone();
    let Some(home) = env::home_dir() else {
        ensure!(
            profile.is_none(),
            "cannot find the home directory to read ~/.aws"
        );
        return Ok(None);
    };
    Ok(Some(AwsSource {
        directory: home.join(".aws"),
        profile,
    }))
}
