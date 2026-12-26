use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// Cách chạy code của một ngôn ngữ trên máy này.
pub struct Language {
    pub id: &'static str,
    /// Chương trình phải có.
    pub tool: &'static str,
    /// Tham số để biết chương trình, hoặc thư viện của nó, dùng được.
    probe: &'static [&'static str],
    file: &'static str,
    /// Lệnh dịch, trống khi chạy thẳng. `{file}` là file code, `{out}` là file chạy được.
    build: &'static [&'static str],
    run: &'static [&'static str],
    /// Những request mà thư viện tự sửa đôi chút theo luật riêng của nó.
    pub cannot: &'static [&'static str],
}

const PLAIN: Language = Language {
    id: "",
    tool: "",
    probe: &["--version"],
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
    let shell = |tool| Language {
        tool,
        run: &["sh", "{file}"],
        ..SHELL
    };
    let language = match id {
        "curl" => shell("curl"),
        "httpie" => shell("http"),
        "wget" => shell("wget"),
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
            probe: &["version"],
            file: "main.go",
            build: &["{tool}", "build", "-o", "{out}", "{file}"],
            run: &["{out}"],
            ..PLAIN
        },
        "java-net-http" => Language {
            tool: "java",
            file: "Main.java",
            run: &["{tool}", "{file}"],
            ..PLAIN
        },
        // Chuẩn FormData đổi dấu xuống dòng thành CRLF.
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
        "powershell" => Language {
            tool: "pwsh",
            file: "main.ps1",
            run: &["{tool}", "-NoProfile", "-File", "{file}"],
            ..PLAIN
        },
        "python-http-client" => python,
        "python-requests" => Language {
            probe: &["-c", "import requests"],
            ..python
        },
        "python-httpx" => Language {
            probe: &["-c", "import httpx"],
            ..python
        },
        "ruby-net-http" => Language {
            tool: "ruby",
            file: "main.rb",
            // Ruby luôn thêm Content-Type của form cho một POST trống.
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
        _ => panic!("chưa biết chạy {id}"),
    };
    let ids = s1post_exchange::snippet::targets()
        .iter()
        .map(|target| target.id);
    let id = ids.into_iter().find(|own| *own == id).unwrap();
    Language { id, ..language }
}

impl Language {
    pub fn is_here(&self, home: &Path) -> bool {
        let mut command = Command::new(self.program());
        quiet(&mut command, home);
        command
            .args(self.probe)
            .output()
            .is_ok_and(|output| output.status.success())
    }

    /// Chạy `code` với thư mục hiện tại là `cwd`.
    pub fn run(&self, code: &str, work: &Path, cwd: &Path) -> Result<(), String> {
        let file = work.join(self.file);
        fs::write(&file, code).unwrap();
        let out = work.join("main.out");
        for (line, here) in [(self.build, work), (self.run, cwd)] {
            let Some((program, args)) = line.split_first() else {
                continue;
            };
            let fill = |text: &str| {
                text.replace("{tool}", &self.program().to_string_lossy())
                    .replace("{file}", &file.to_string_lossy())
                    .replace("{out}", &out.to_string_lossy())
            };
            let mut command = Command::new(fill(program));
            quiet(&mut command, work);
            command
                .args(args.iter().map(|arg| fill(arg)))
                .current_dir(here);
            let output = command.output().map_err(|error| error.to_string())?;
            if !output.status.success() {
                let words = String::from_utf8_lossy(&output.stderr).into_owned();
                return Err(format!("{} {words}", output.status));
            }
        }
        Ok(())
    }

    fn program(&self) -> PathBuf {
        // Lệnh của chính dự án nằm cạnh file test, nếu đã build.
        let here = std::env::current_exe().unwrap();
        let built = here.ancestors().nth(2).unwrap().join(self.tool);
        if self.tool == "s1post" && built.exists() {
            return built;
        }
        self.tool.into()
    }
}

/// Không đọc cấu hình riêng của người chạy test, như `~/.curlrc`.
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
