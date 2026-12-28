use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// How one language's code runs on this machine.
pub struct Language {
    pub id: &'static str,
    /// Programs that must exist.
    pub tool: &'static str,
    /// Commands to learn whether the program and its library work. Libraries are found through
    /// `NODE_PATH`, `CLASSPATH` or the Python environment first in `PATH`.
    probe: &'static [&'static str],
    file: &'static str,
    /// Compile command, empty when run directly. `{file}` is the source, `{out}` the binary.
    build: &'static [&'static str],
    run: &'static [&'static str],
    /// Requests the library alters slightly by its own rules.
    pub cannot: &'static [&'static str],
}

const PLAIN: Language = Language {
    id: "",
    tool: "",
    probe: &["{tool}", "--version"],
    file: "main",
    build: &[],
    run: &["{file}"],
    cannot: &[],
};

const SHELL: Language = Language {
    tool: "sh",
    file: "main.sh",
    run: &["{tool}", "{file}"],
    ..PLAIN
};

const RUNNERS: [(&str, &str); 10] = [
    ("csharp-restsharp", "run-csharp-restsharp"),
    ("dart-dio", "run-dart-dio"),
    ("dart-http", "run-dart-http"),
    ("js-jquery", "run-js-jquery"),
    ("js-xhr", "run-js-xhr"),
    ("ocaml-cohttp", "run-ocaml-cohttp"),
    ("php-guzzle", "run-php-guzzle"),
    ("php-http-request2", "run-php-http-request2"),
    ("php-pecl-http", "run-php-pecl-http"),
    ("rust-reqwest", "run-rust-reqwest"),
];

pub fn find(id: &str) -> Language {
    let node = Language {
        tool: "node",
        file: "main.cjs",
        run: &["{tool}", "{file}"],
        ..PLAIN
    };
    let python = Language {
        tool: "python3",
        file: "main.py",
        run: &["{tool}", "{file}"],
        ..PLAIN
    };
    let java = Language {
        tool: "java",
        file: "Main.java",
        run: &["{tool}", "{file}"],
        ..PLAIN
    };
    let shell = |tool| Language {
        tool,
        run: &["sh", "{file}"],
        ..SHELL
    };
    let language = match id {
        "curl" => shell("curl"),
        "httpie" => shell("http"),
        // On a redirect it does not follow, wget sends correctly but exits with code 8.
        "wget" => Language {
            cannot: &["do not follow"],
            ..shell("wget")
        },
        "s1post" => shell("s1post"),
        "c-libcurl" => Language {
            tool: "clang",
            file: "main.c",
            build: &["{tool}", "{file}", "-lcurl", "-o", "{out}"],
            run: &["{out}"],
            ..PLAIN
        },
        "go" => Language {
            tool: "go",
            probe: &["{tool}", "version"],
            file: "main.go",
            build: &["{tool}", "build", "-o", "{out}", "{file}"],
            run: &["{out}"],
            ..PLAIN
        },
        "java-net-http" => java,
        "java-okhttp" => Language {
            probe: &["javap", "okhttp3.OkHttpClient"],
            ..java
        },
        "java-unirest" => Language {
            probe: &["javap", "kong.unirest.core.Unirest"],
            ..java
        },
        "kotlin-okhttp" => Language {
            tool: "kotlinc",
            probe: &["javap", "okhttp3.OkHttpClient"],
            file: "main.kt",
            build: &[
                "{tool}",
                "-nowarn",
                "-cp",
                "{classpath}",
                "{file}",
                "-d",
                "{out}.jar",
            ],
            run: &["java", "-cp", "{out}.jar:{classpath}", "MainKt"],
            ..PLAIN
        },
        "csharp-httpclient" => Language {
            tool: "dotnet",
            file: "main.cs",
            run: &["{tool}", "run", "{file}"],
            ..PLAIN
        },
        // The FormData standard turns newlines into CRLF.
        "js-fetch" => Language {
            file: "main.mjs",
            cannot: &["two lines in a part"],
            ..node
        },
        "node-fetch" => Language {
            cannot: &["two lines in a part"],
            ..node
        },
        "node-https" => node,
        "node-axios" => Language {
            probe: &["node", "-e", "require('axios'); require('form-data')"],
            cannot: &["no body"],
            ..node
        },
        "node-request" => Language {
            probe: &["node", "-e", "require('request')"],
            ..node
        },
        "node-unirest" => Language {
            probe: &["node", "-e", "require('unirest')"],
            ..node
        },
        "r-httr" => Language {
            tool: "Rscript",
            probe: &["{tool}", "-e", "library(httr)"],
            file: "main.R",
            run: &["{tool}", "{file}"],
            ..PLAIN
        },
        "r-rcurl" => Language {
            tool: "Rscript",
            probe: &["{tool}", "-e", "library(RCurl)"],
            file: "main.R",
            run: &["{tool}", "{file}"],
            ..PLAIN
        },
        "objc-nsurlsession" => Language {
            tool: "clang",
            file: "main.m",
            build: &[
                "{tool}",
                "-fobjc-arc",
                "-framework",
                "Foundation",
                "{file}",
                "-o",
                "{out}",
            ],
            run: &["{out}"],
            ..PLAIN
        },
        "php-curl" => Language {
            tool: "php",
            file: "main.php",
            run: &["{tool}", "{file}"],
            ..PLAIN
        },
        // These three libraries add the form Content-Type to an empty POST.
        "powershell" => Language {
            tool: "pwsh",
            cannot: &["no body"],
            file: "main.ps1",
            run: &["{tool}", "-NoProfile", "-File", "{file}"],
            ..PLAIN
        },
        "python-http-client" => python,
        "python-requests" => Language {
            probe: &["python3", "-c", "import requests"],
            ..python
        },
        "python-httpx" => Language {
            probe: &["python3", "-c", "import httpx"],
            ..python
        },
        "ruby-net-http" => Language {
            tool: "ruby",
            file: "main.rb",
            cannot: &["no body"],
            run: &["{tool}", "{file}"],
            ..PLAIN
        },
        "swift-urlsession" => Language {
            tool: "swiftc",
            file: "main.swift",
            build: &["{tool}", "{file}", "-o", "{out}"],
            run: &["{out}"],
            ..PLAIN
        },
        // A library that needs a whole project (Cargo, NuGet, Composer…) requires a `run-<id>
        // <file>` command on the machine that runs a file inside such a project.
        _ => Language {
            tool: RUNNERS.iter().find(|(own, _)| *own == id).unwrap().1,
            probe: &["which", "{tool}"],
            run: &["{tool}", "{file}"],
            // Browsers keep the `Cookie` header to themselves, and forms follow the same standard
            // as `fetch`.
            cannot: match id {
                "js-jquery" | "js-xhr" => &["two lines in a part", "bearer"],
                _ => &[],
            },
            ..PLAIN
        },
    };
    let ids = s1post_exchange::snippet::targets()
        .iter()
        .map(|target| target.id);
    let id = ids.into_iter().find(|own| *own == id).unwrap();
    Language { id, ..language }
}

impl Language {
    pub fn is_here(&self, home: &Path) -> bool {
        self.command(self.probe, home, "", "")
            .output()
            .is_ok_and(|output| output.status.success())
    }

    /// Runs `code` with `cwd` as current directory.
    pub fn run(&self, code: &str, work: &Path, cwd: &Path) -> Result<(), String> {
        let file = work.join(self.file);
        fs::write(&file, code).unwrap();
        let out = work.join("main.out");
        for (line, here) in [(self.build, work), (self.run, cwd)] {
            if line.is_empty() {
                continue;
            }
            let mut command =
                self.command(line, work, &file.to_string_lossy(), &out.to_string_lossy());
            let output = command.current_dir(here).output();
            let output = output.map_err(|error| error.to_string())?;
            if !output.status.success() {
                let words = String::from_utf8_lossy(&output.stderr).into_owned();
                return Err(format!("{} {words}", output.status));
            }
        }
        Ok(())
    }

    fn command(&self, line: &[&str], home: &Path, file: &str, out: &str) -> Command {
        let classpath = std::env::var("CLASSPATH").unwrap_or_default();
        let mut words = line.iter().map(|word| {
            word.replace("{tool}", &self.program().to_string_lossy())
                .replace("{file}", file)
                .replace("{out}", out)
                .replace("{classpath}", &classpath)
        });
        let mut command = Command::new(words.next().unwrap());
        quiet(&mut command, home);
        command.args(words);
        command
    }

    fn program(&self) -> PathBuf {
        // The project's own command next to the test file, if built.
        let here = std::env::current_exe().unwrap();
        let built = here.ancestors().nth(2).unwrap().join(self.tool);
        if self.tool == "s1post" && built.exists() {
            return built;
        }
        self.tool.into()
    }
}

/// Does not read the tester's own configuration, such as `~/.curlrc`.
fn quiet(command: &mut Command, home: &Path) {
    let built = std::env::current_exe().unwrap();
    let mut paths = vec![built.ancestors().nth(2).unwrap().to_owned()];
    paths.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    command
        .env("HOME", home)
        .env("PATH", std::env::join_paths(paths).unwrap())
        .env("LANG", "en_US.UTF-8")
        .env("GOCACHE", home.join("go-cache"))
        .env("GOTOOLCHAIN", "local")
        .env("GOFLAGS", "-mod=mod")
        .env("NO_PROXY", "*");
}
