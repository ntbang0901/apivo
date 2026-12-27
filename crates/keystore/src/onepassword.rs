//! 1Password qua lệnh `op`: app 1Password đang mở trên máy, hoặc service account.

use serde_json::Value;

use crate::{
    Entry, Keeper, OnePassword as Config, OnePasswordSignIn, Page, Place, Reach,
    SERVICE_ACCOUNT_TOKEN, Sessions, Status, Store, Trouble, TroubleKind,
    keeper::Fetched,
    process::{Output, Run},
};

const SERVICE_ACCOUNT: &str = "OP_SERVICE_ACCOUNT_TOKEN";

pub(crate) fn status(store: &Store, config: &Config) -> Status {
    let needs_token = config.sign_in == OnePasswordSignIn::ServiceAccount;
    if needs_token && store.credentials.get(SERVICE_ACCOUNT_TOKEN).is_none() {
        return Status::NoCredentials;
    }
    Status::Ready { until: None }
}

async fn op(
    keeper: &Keeper,
    store: &Store,
    config: &Config,
    args: &[&str],
    what: &str,
    sessions: &dyn Sessions,
) -> Result<Vec<u8>, Trouble> {
    let mut args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let account = config.account.trim();
    let mut env = vec![];
    match config.sign_in {
        OnePasswordSignIn::App => {
            if !account.is_empty() {
                args.push(format!("--account={account}"));
            }
        }
        OnePasswordSignIn::ServiceAccount => {
            let token = store
                .credentials
                .get(SERVICE_ACCOUNT_TOKEN)
                .ok_or_else(|| Trouble::other("chưa điền service account token"))?;
            env.push((SERVICE_ACCOUNT, token));
        }
    }
    let run = Run {
        program: "op",
        args: &args,
        env: &env,
        // Token sót trong môi trường sẽ thắng app 1Password mà không ai hay.
        without: &[SERVICE_ACCOUNT],
        what: what.to_owned(),
    };
    let output = keeper.run(store, run, sessions).await.map_err(|trouble| {
        if trouble.kind == TroubleKind::NoTool {
            Trouble::new(
                TroubleKind::NoTool,
                "không tìm thấy lệnh \"op\". Cài 1Password CLI (macOS: brew install 1password-cli) \
                 rồi bấm Tìm lại",
            )
        } else {
            trouble
        }
    })?;
    match output.code {
        Some(0) => Ok(output.stdout),
        _ => Err(refused(&output)),
    }
}

/// Lỗi của `op` là câu tiếng Anh cho người đọc, nên nhận ra theo chữ.
fn refused(output: &Output) -> Trouble {
    let said = output.stderr.to_lowercase();
    let has = |words: &str| said.contains(words);
    if has("no accounts configured") {
        return Trouble::new(
            TroubleKind::SignIn,
            "1Password chưa cho lệnh op dùng tài khoản nào. Trong app 1Password bật \"Integrate with \
             1Password CLI\". Trên macOS 27, cho app này đọc \"Data shared by 1Password\" ở Privacy & \
             Security, Files & Folders",
        );
    }
    if has("isn't a vault")
        || has("isn't an item")
        || has("could not find")
        || has("doesn't have a field")
    {
        return Trouble::missing(format!("1Password không có chỗ này: {}", output.stderr));
    }
    if has("authorization") || has("not currently signed in") || has("session expired") {
        return Trouble::new(
            TroubleKind::Denied,
            format!("1Password chưa cho phép đọc: {}", output.stderr),
        );
    }
    let why = match output.stderr.as_str() {
        "" => format!("mã thoát {}", output.code.unwrap_or(-1)),
        text => text.to_owned(),
    };
    Trouble::other(format!("lệnh op báo lỗi: {why}"))
}

pub(crate) async fn read(
    keeper: &Keeper,
    store: &Store,
    config: &Config,
    place: &Place,
    sessions: &dyn Sessions,
) -> Result<Fetched, Trouble> {
    let address = place.path.as_str();
    if !address.starts_with("op://") {
        return Err(Trouble::other(
            "chỗ lấy của 1Password là địa chỉ op://…, chép từ app 1Password bằng Copy Secret Reference",
        ));
    }
    let args = ["read", "--no-newline", address];
    let what = format!("op read {address}");
    let out = op(keeper, store, config, &args, &what, sessions).await?;
    let value = String::from_utf8(out)
        .map_err(|_| Trouble::other("giá trị này không phải chữ nên không đặt vào request được"))?;
    if value.is_empty() {
        return Err(Trouble::missing("giá trị ở chỗ này đang trống trong kho"));
    }
    let query = address.split_once('?').map_or("", |(_, query)| query);
    let changes = query
        .split('&')
        .any(|part| part == "attribute=otp" || part == "attr=otp");
    Ok(Fetched {
        volatile: changes,
        ..Fetched::plain(Value::String(value))
    })
}

fn listed(out: &[u8]) -> Result<Value, Trouble> {
    serde_json::from_slice(out).map_err(|_| Trouble::other("lệnh op trả lời không phải JSON"))
}

/// `at` trống là các vault, `vault:<id>` là các mục, `item:<vault>:<id>` là các trường của một mục.
pub(crate) async fn browse(
    keeper: &Keeper,
    store: &Store,
    config: &Config,
    at: &str,
    query: &str,
    sessions: &dyn Sessions,
) -> Result<Page, Trouble> {
    let text = |value: &Value, name: &str| value[name].as_str().map(str::to_owned);
    let mut entries: Vec<Entry> = if at.is_empty() {
        let args = ["vault", "list", "--format", "json"];
        let out = op(keeper, store, config, &args, "op vault list", sessions).await?;
        let vaults = listed(&out)?;
        let vaults = vaults.as_array().into_iter().flatten();
        vaults
            .filter_map(|vault| {
                Some(Entry {
                    name: text(vault, "name")?,
                    place: format!("vault:{}", text(vault, "id")?),
                    folder: true,
                })
            })
            .collect()
    } else if let Some(vault) = at.strip_prefix("vault:") {
        let args = ["item", "list", "--vault", vault, "--format", "json"];
        let out = op(keeper, store, config, &args, "op item list", sessions).await?;
        let items = listed(&out)?;
        let items = items.as_array().into_iter().flatten();
        items
            .filter_map(|item| {
                Some(Entry {
                    name: text(item, "title")?,
                    place: format!("item:{vault}:{}", text(item, "id")?),
                    folder: true,
                })
            })
            .collect()
    } else if let Some((vault, item)) = at.strip_prefix("item:").and_then(|at| at.split_once(':')) {
        let args = ["item", "get", item, "--vault", vault, "--format", "json"];
        let out = op(keeper, store, config, &args, "op item get", sessions).await?;
        let item = listed(&out)?;
        let fields = item["fields"].as_array().into_iter().flatten();
        // Câu trả lời có cả giá trị: chỉ lấy tên và địa chỉ, phần còn lại bỏ ngay ở đây.
        fields
            .filter_map(|field| {
                Some(Entry {
                    name: text(field, "label")?,
                    place: text(field, "reference")?,
                    folder: false,
                })
            })
            .collect()
    } else {
        return Err(Trouble::other("không duyệt được chỗ này"));
    };
    let wanted = query.trim().to_lowercase();
    entries.retain(|entry| entry.name.to_lowercase().contains(&wanted));
    Ok(Page {
        entries,
        next: None,
    })
}

pub(crate) async fn check(
    keeper: &Keeper,
    store: &Store,
    config: &Config,
    sessions: &dyn Sessions,
) -> Result<Reach, Trouble> {
    let found = browse(keeper, store, config, "", "", sessions).await?;
    Ok(Reach {
        signed_in: true,
        detail: format!("Lệnh op đọc được {} vault", found.entries.len()),
    })
}
