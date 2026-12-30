use std::{
    collections::BTreeMap,
    fs,
    net::TcpListener,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
};

use std::net::{IpAddr, Ipv4Addr};

use super::{
    reach::{Found, addresses},
    *,
};

/// Stands in for systemd or launchd: starting the service makes something answer `hello` on the
/// address in `server.yaml`.
#[derive(Default)]
struct Fake {
    calls: Vec<String>,
    serving: Option<(Arc<AtomicBool>, JoinHandle<()>)>,
    /// The service starts but never answers.
    broken: bool,
}

impl Fake {
    fn start(&mut self, data: &Path) {
        let listen = Config::load(data).unwrap().listen;
        if self.broken {
            return;
        }
        let listener = TcpListener::bind(listen).unwrap();
        listener.set_nonblocking(true).unwrap();
        let stopped = Arc::new(AtomicBool::new(false));
        let stop = stopped.clone();
        let thread = std::thread::spawn(move || {
            use std::io::{Read as _, Write as _};
            while !stop.load(Ordering::SeqCst) {
                let Ok((mut stream, _)) = listener.accept() else {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                };
                stream.set_nonblocking(false).unwrap();
                let _ = stream.read(&mut [0; 512]);
                let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n");
            }
        });
        self.serving = Some((stopped, thread));
    }

    fn stop(&mut self) {
        if let Some((stop, thread)) = self.serving.take() {
            stop.store(true, Ordering::SeqCst);
            thread.join().unwrap();
        }
    }
}

struct Setting {
    dir: tempfile::TempDir,
    fake: Arc<Mutex<Fake>>,
    machine: Machine,
}

impl Drop for Setting {
    fn drop(&mut self) {
        self.fake.lock().unwrap().stop();
    }
}

impl Setting {
    fn new(system: System) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let fake = Arc::new(Mutex::new(Fake::default()));
        let exe = dir.path().join("downloaded");
        fs::write(&exe, "the program").unwrap();
        let data = dir.path().join("data");
        let answering = fake.clone();
        let started = data.clone();
        let run = move |program: &str, args: &[&str]| {
            let mut fake = answering.lock().unwrap();
            fake.calls.push(format!("{program} {}", args.join(" ")));
            match (program, args.first().copied().unwrap_or_default()) {
                ("id", "-u") => Ok(rustix::process::geteuid().as_raw().to_string()),
                ("id", "-g") => Ok(rustix::process::getegid().as_raw().to_string()),
                ("systemctl", "restart") | ("launchctl", "bootstrap") => {
                    fake.start(&started);
                    Ok(String::new())
                }
                ("systemctl", "stop") | ("launchctl", "bootout") => {
                    fake.stop();
                    Ok(String::new())
                }
                ("systemctl", "is-active") if fake.serving.is_some() => Ok("active\n".into()),
                ("launchctl", "print") if fake.serving.is_some() => Ok("state = running".into()),
                ("systemctl", "is-active") | ("launchctl", "print") => Err("not running".into()),
                _ => Ok(String::new()),
            }
        };
        let machine = Machine {
            system,
            uid: if system == System::Mac { 501 } else { 0 },
            home: dir.path().join("home"),
            root: dir.path().join("root"),
            exe,
            patience: Duration::from_millis(600),
            run: Box::new(run),
        };
        Self { dir, fake, machine }
    }

    fn data(&self) -> PathBuf {
        self.dir.path().join("data")
    }

    fn options(&self) -> Options {
        Options {
            data: self.data(),
            login: "an".into(),
            password: format!("a long enough passphrase {}", std::process::id()),
            listen: Some(free_address()),
            address: Some("https://apivo.example.com".into()),
            tls: Some(TlsMode::Proxy),
            trusted_proxies: vec![Ipv4Addr::LOCALHOST.into()],
            ..Options::default()
        }
    }

    async fn install(&self, options: Option<Options>) -> Result<String, Trouble> {
        install(&self.machine, &self.data(), service::USUAL_NAME, options).await
    }

    fn calls(&self) -> Vec<String> {
        std::mem::take(&mut self.fake.lock().unwrap().calls)
    }
}

fn free_address() -> SocketAddr {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
}

/// Every file under `folder` with its bytes.
fn files(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut all = BTreeMap::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        match path.is_dir() {
            true => all.extend(files(&path)),
            false => {
                let bytes = fs::read(&path).unwrap();
                all.insert(path, bytes);
            }
        }
    }
    all
}

#[tokio::test]
async fn linux_gets_a_systemd_service_and_running_again_keeps_the_data() {
    let setting = Setting::new(System::Linux { systemd: true });
    let said = setting.install(Some(setting.options())).await.unwrap();
    for words in [
        "Address: https://apivo.example.com",
        "Invite link: ",
        "reverse_proxy 127.0.0.1:",
        "sudo -u apivo apivo-server status",
        "sudo systemctl disable --now apivo-server",
    ] {
        assert!(said.contains(words), "{words}\n{said}");
    }
    let root = setting.dir.path().join("root");
    let program = root.join("usr/local/bin/apivo-server");
    assert_eq!(fs::read(&program).unwrap(), b"the program");
    let unit = fs::read_to_string(root.join("etc/systemd/system/apivo-server.service")).unwrap();
    let data = setting.data();
    for line in [
        format!(
            "ExecStart={} serve --data {}",
            program.display(),
            data.display()
        ),
        format!("ReadWritePaths={}", data.display()),
        "User=apivo".into(),
    ] {
        assert!(unit.lines().any(|found| found == line), "{line}\n{unit}");
    }
    let calls = setting.calls();
    let asked = |call: &str| calls.iter().position(|found| found == call);
    let [reload, enable, restart] = [
        "systemctl daemon-reload",
        "systemctl enable apivo-server",
        "systemctl restart apivo-server",
    ]
    .map(|call| asked(call).unwrap_or_else(|| panic!("no {call} in {calls:?}")));
    assert!(reload < enable && enable < restart, "{calls:?}");

    let before = files(&data);
    fs::write(&setting.machine.exe, "a newer program").unwrap();
    let again = setting.install(None).await.unwrap();
    assert!(again.contains("left as they were"), "{again}");
    assert!(!again.contains("Recovery code:"), "{again}");
    assert_eq!(files(&data), before);
    assert_eq!(fs::read(&program).unwrap(), b"a newer program");
}

#[tokio::test]
async fn a_mac_gets_a_launch_agent_of_the_user() {
    let setting = Setting::new(System::Mac);
    let said = setting.install(Some(setting.options())).await.unwrap();
    assert!(said.contains("only while you are logged in"), "{said}");
    assert!(
        said.contains("launchctl bootout gui/501/app.apivo.apivo-server"),
        "{said}"
    );
    assert!(!said.contains("sudo"), "{said}");
    let home = setting.dir.path().join("home");
    let plist = home.join("Library/LaunchAgents/app.apivo.apivo-server.plist");
    let text = fs::read_to_string(&plist).unwrap();
    assert_eq!(
        text,
        service::plist(
            "app.apivo.apivo-server",
            &home.join(".local/bin/apivo-server").display().to_string(),
            &setting.data().display().to_string(),
            &home
                .join("Library/Logs/apivo-server.log")
                .display()
                .to_string(),
        )
    );
    let calls = setting.calls();
    let started = format!("launchctl bootstrap gui/501 {}", plist.display());
    assert!(calls.contains(&started), "{calls:?}");

    let before = files(&setting.data());
    setting.install(None).await.unwrap();
    assert_eq!(files(&setting.data()), before);
}

#[tokio::test]
async fn a_server_that_does_not_answer_is_not_called_running() {
    let setting = Setting::new(System::Linux { systemd: true });
    setting.fake.lock().unwrap().broken = true;
    let error = setting.install(Some(setting.options())).await.unwrap_err();
    let error = error.to_string();
    assert!(error.contains("did not answer"), "{error}");
    assert!(error.contains("journalctl -u apivo-server"), "{error}");
    // Running it again finishes the job.
    setting.fake.lock().unwrap().broken = false;
    setting.install(None).await.unwrap();
}

#[tokio::test]
async fn another_program_on_the_port_is_not_taken_for_the_server() {
    let setting = Setting::new(System::Linux { systemd: true });
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let options = Options {
        listen: Some(taken.local_addr().unwrap()),
        ..setting.options()
    };
    let error = setting
        .install(Some(options))
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("something else already listens"), "{error}");
    assert!(!setting.dir.path().join("root").exists());
}

#[test]
fn a_machine_that_cannot_take_the_service_is_named_before_any_question() {
    let data = Path::new("/var/lib/apivo");
    let said = |system, uid, data: &Path| {
        let mut setting = Setting::new(system);
        setting.machine.uid = uid;
        check_machine(&setting.machine, data, "/tmp/apivo-server install --for me")
            .map_err(|error| error.to_string())
    };
    let linux = System::Linux { systemd: true };
    assert!(said(linux, 0, data).is_ok());
    let error = said(linux, 1000, data).unwrap_err();
    assert!(
        error.contains("sudo /tmp/apivo-server install --for me"),
        "{error}"
    );
    let error = said(linux, 0, Path::new("/home/an/server")).unwrap_err();
    assert!(error.contains("/home"), "{error}");
    let error = said(System::Linux { systemd: false }, 0, data).unwrap_err();
    assert!(
        error.contains("serve") && error.contains("Ctrl-C"),
        "{error}"
    );
    assert!(
        said(System::Mac, 0, data)
            .unwrap_err()
            .contains("without sudo")
    );
    assert!(said(System::Mac, 501, data).is_ok());
    assert!(said(System::Other, 0, data).is_err());
}

fn found(listed: &[(&str, &str)]) -> Vec<Found> {
    listed
        .iter()
        .map(|(ip, on)| Found {
            ip: ip.parse().unwrap(),
            on: (*on).into(),
        })
        .collect()
}

#[test]
fn the_addresses_of_the_machine_are_read_from_either_listing() {
    let ifconfig = "lo0: flags=8049<UP,LOOPBACK,RUNNING,MULTICAST> mtu 16384
\tinet 127.0.0.1 netmask 0xff000000
\tinet6 ::1 prefixlen 128
en0: flags=8863<UP,BROADCAST,SMART,RUNNING,SIMPLEX,MULTICAST> mtu 1500
\tether aa:bb:cc:dd:ee:ff
\tinet 192.168.1.10 netmask 0xffffff00 broadcast 192.168.1.255
\tinet 169.254.3.4 netmask 0xffff0000
utun3: flags=8051<UP,POINTOPOINT,RUNNING,MULTICAST> mtu 1280
\tinet 100.101.102.103 --> 100.101.102.103 netmask 0xffffffff
";
    assert_eq!(
        addresses(ifconfig),
        found(&[("192.168.1.10", "en0"), ("100.101.102.103", "utun3")])
    );
    let ip = "1: lo    inet 127.0.0.1/8 scope host lo\\       valid_lft forever
2: eth0    inet 10.0.0.5/24 brd 10.0.0.255 scope global eth0\\       valid_lft forever
3: docker0    inet 172.17.0.1/16 scope global docker0
";
    assert_eq!(
        addresses(ip),
        found(&[("10.0.0.5", "eth0"), ("172.17.0.1", "docker0")])
    );
}

/// The options the answers make: where it listens, what others type, how it is encrypted.
fn answered(
    reach: Reach,
    given: Options,
    listed: &[(&str, &str)],
) -> Result<(String, Option<String>, Option<TlsMode>), String> {
    let mut options = given;
    reach_options(reach, &mut options, &found(listed), false).map_err(|e| e.to_string())?;
    settings::of(&options).map_err(|e| e.to_string())?;
    Ok((
        options.listen.unwrap().to_string(),
        options.address,
        options.tls,
    ))
}

fn given(address: Option<&str>) -> Options {
    Options {
        address: address.map(str::to_owned),
        data: PathBuf::from("/nowhere"),
        ..Options::default()
    }
}

fn made(
    listen: &str,
    address: Option<&str>,
    tls: Option<TlsMode>,
) -> (String, Option<String>, Option<TlsMode>) {
    (listen.into(), address.map(str::to_owned), tls)
}

#[test]
fn for_me_it_listens_on_this_machine_only() {
    let home = [("192.168.1.10", "en0")];
    assert_eq!(
        answered(Reach::Me, given(None), &home),
        Ok(made("127.0.0.1:8443", None, None))
    );
    let others = answered(Reach::Me, given(Some("192.168.1.10")), &home);
    assert!(others.unwrap_err().contains("--for lan"));
    let open = Options {
        listen: Some("0.0.0.0:8443".parse().unwrap()),
        ..given(None)
    };
    assert!(answered(Reach::Me, open, &home).is_err());
}

#[test]
fn for_a_network_it_listens_on_that_address_and_never_on_all_of_them() {
    let one = [("192.168.1.10", "en0"), ("8.8.4.4", "en1")];
    assert_eq!(
        answered(Reach::Lan, given(None), &one),
        Ok(made(
            "192.168.1.10:8443",
            Some("https://192.168.1.10:8443"),
            None
        ))
    );
    assert_eq!(
        answered(Reach::Lan, given(Some("10.0.0.5:9000")), &one),
        Ok(made("10.0.0.5:9000", Some("https://10.0.0.5:9000"), None))
    );
    // A name for others, the address to listen on from what the machine has.
    assert_eq!(
        answered(Reach::Lan, given(Some("nas.local")), &one),
        Ok(made(
            "192.168.1.10:8443",
            Some("https://nas.local:8443"),
            None
        ))
    );
    let two = [("192.168.1.10", "en0"), ("10.0.0.5", "eth1")];
    let asked = answered(Reach::Lan, given(None), &two).unwrap_err();
    assert!(
        asked.contains("192.168.1.10 (en0), 10.0.0.5 (eth1)"),
        "{asked}"
    );
    let none = answered(Reach::Lan, given(None), &[("8.8.4.4", "en0")]);
    assert!(none.unwrap_err().contains("--for internet"));
    let public = answered(Reach::Lan, given(Some("8.8.4.4")), &one).unwrap_err();
    assert!(public.contains("anyone on the Internet"), "{public}");
    let all = Options {
        listen: Some("0.0.0.0:8443".parse().unwrap()),
        ..given(Some("192.168.1.10"))
    };
    assert!(answered(Reach::Lan, all, &one).is_err());
}

#[test]
fn for_the_internet_the_certificate_decides_how_it_listens() {
    let typed = || given(Some("apivo.example.com"));
    assert_eq!(
        answered(Reach::Internet, typed(), &[]),
        Ok(made(
            "0.0.0.0:8443",
            Some("https://apivo.example.com:8443"),
            Some(TlsMode::SelfSigned)
        ))
    );
    let files = Options {
        certificate: Some("/c.pem".into()),
        key: Some("/k.pem".into()),
        ..typed()
    };
    assert_eq!(
        answered(Reach::Internet, files, &[]),
        Ok(made(
            "0.0.0.0:8443",
            Some("https://apivo.example.com:8443"),
            Some(TlsMode::Files)
        ))
    );
    let mut proxied = Options {
        tls: Some(TlsMode::Proxy),
        ..typed()
    };
    reach_options(Reach::Internet, &mut proxied, &[], false).unwrap();
    assert_eq!(proxied.listen.unwrap().to_string(), "127.0.0.1:8443");
    assert_eq!(
        proxied.address.as_deref(),
        Some("https://apivo.example.com")
    );
    assert_eq!(proxied.trusted_proxies, [IpAddr::from(Ipv4Addr::LOCALHOST)]);
    let half = Options {
        certificate: Some("/c.pem".into()),
        ..typed()
    };
    assert!(
        answered(Reach::Internet, half, &[])
            .unwrap_err()
            .contains("--key")
    );
    assert!(
        answered(Reach::Internet, given(None), &[])
            .unwrap_err()
            .contains("--address")
    );
    assert!(answered(Reach::Internet, given(Some("localhost")), &[]).is_err());
}
