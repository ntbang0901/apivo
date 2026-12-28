//! Key formats of each provider, written from their public documentation.

/// Characters allowed in the body of a key.
#[derive(Clone, Copy)]
pub enum Set {
    Alnum,
    /// Letters, digits, `_` and `-`.
    Word,
    /// Like `Word`, plus the dot.
    Dotted,
    Hex,
    /// Upper case letters and digits.
    Upper,
    Base64,
    /// The path of a webhook.
    Path,
}

impl Set {
    pub fn holds(self, byte: u8) -> bool {
        match self {
            Self::Alnum => byte.is_ascii_alphanumeric(),
            Self::Word => byte.is_ascii_alphanumeric() || b"_-".contains(&byte),
            Self::Dotted => byte.is_ascii_alphanumeric() || b"_-.".contains(&byte),
            Self::Hex => byte.is_ascii_hexdigit(),
            Self::Upper => byte.is_ascii_uppercase() || byte.is_ascii_digit(),
            Self::Base64 => byte.is_ascii_alphanumeric() || b"+/=".contains(&byte),
            Self::Path => byte.is_ascii_alphanumeric() || b"_-/.?=&%@:+".contains(&byte),
        }
    }
}

/// Result of the extra check on a spot with the right prefix and length.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Sure,
    /// Right shape but wrong checksum: possibly a fake or mistyped key.
    Likely,
    No,
}

/// A kind of key recognised by its prefix.
pub struct Rule {
    pub id: &'static str,
    pub label: &'static str,
    /// The page that manages keys, where they are revoked. Empty when everyone has their own address.
    pub manage: &'static str,
    pub prefixes: &'static [&'static str],
    pub set: Set,
    /// Length of the part after the prefix.
    pub min: usize,
    pub max: usize,
    /// `false` when the prefix is only a name in front, not part of the key.
    pub keeps_prefix: bool,
    /// Check of the part after the prefix.
    pub check: Option<fn(&str) -> Verdict>,
}

const fn rule(
    id: &'static str,
    label: &'static str,
    manage: &'static str,
    prefixes: &'static [&'static str],
    set: Set,
    min: usize,
    max: usize,
) -> Rule {
    Rule {
        id,
        label,
        manage,
        prefixes,
        set,
        min,
        max,
        keeps_prefix: true,
        check: None,
    }
}

impl Rule {
    const fn checked(mut self, check: fn(&str) -> Verdict) -> Self {
        self.check = Some(check);
        self
    }

    const fn value_only(mut self) -> Self {
        self.keeps_prefix = false;
        self
    }
}

use Set::{Alnum, Base64, Dotted, Hex, Path, Upper, Word};

const GITHUB: &str = "https://github.com/settings/tokens";
const GITLAB: &str = "https://gitlab.com/-/user_settings/personal_access_tokens";
const SLACK: &str = "https://api.slack.com/apps";
const STRIPE: &str = "https://dashboard.stripe.com/apikeys";
const OPENAI: &str = "https://platform.openai.com/api-keys";
const GOOGLE: &str = "https://console.cloud.google.com/apis/credentials";
const AWS: &str = "https://console.aws.amazon.com/iam/home#/security_credentials";
const AZURE: &str = "https://portal.azure.com/";
const SHOPIFY: &str = "https://partners.shopify.com/";

pub const RULES: &[Rule] = &[
    rule(
        "aws-access-key",
        "AWS access key ID",
        AWS,
        &["AKIA", "ASIA"],
        Upper,
        16,
        16,
    ),
    rule(
        "aws-bedrock-key",
        "Amazon Bedrock API key",
        AWS,
        &["ABSK"],
        Base64,
        100,
        300,
    ),
    rule(
        "google-api-key",
        "Google API key",
        GOOGLE,
        &["AIza"],
        Word,
        35,
        35,
    ),
    rule(
        "google-oauth-secret",
        "Google OAuth client secret",
        GOOGLE,
        &["GOCSPX-"],
        Word,
        28,
        28,
    ),
    rule(
        "google-access-token",
        "Google OAuth access token",
        GOOGLE,
        &["ya29."],
        Dotted,
        30,
        2048,
    ),
    rule(
        "google-refresh-token",
        "Google OAuth refresh token",
        GOOGLE,
        &["1//0"],
        Word,
        30,
        200,
    ),
    rule(
        "azure-storage-key",
        "Azure Storage account key",
        AZURE,
        &["AccountKey="],
        Base64,
        86,
        90,
    )
    .value_only(),
    rule(
        "azure-shared-key",
        "Azure shared access key",
        AZURE,
        &["SharedAccessKey="],
        Base64,
        43,
        90,
    )
    .value_only(),
    rule(
        "github-pat",
        "GitHub personal access token",
        GITHUB,
        &["ghp_"],
        Alnum,
        36,
        36,
    )
    .checked(crc_suffix),
    rule(
        "github-oauth",
        "GitHub OAuth token",
        GITHUB,
        &["gho_"],
        Alnum,
        36,
        36,
    )
    .checked(crc_suffix),
    rule(
        "github-app",
        "GitHub app token",
        GITHUB,
        &["ghu_", "ghs_"],
        Alnum,
        36,
        36,
    )
    .checked(crc_suffix),
    rule(
        "github-refresh",
        "GitHub refresh token",
        GITHUB,
        &["ghr_"],
        Alnum,
        36,
        80,
    ),
    rule(
        "github-fine-grained",
        "GitHub fine-grained token",
        GITHUB,
        &["github_pat_"],
        Word,
        70,
        100,
    ),
    rule(
        "gitlab-pat",
        "GitLab personal access token",
        GITLAB,
        &["glpat-"],
        Dotted,
        20,
        300,
    ),
    rule(
        "gitlab-deploy",
        "GitLab deploy token",
        GITLAB,
        &["gldt-"],
        Word,
        20,
        60,
    ),
    rule(
        "gitlab-runner",
        "GitLab runner token",
        GITLAB,
        &["glrt-", "GR1348941"],
        Dotted,
        20,
        300,
    ),
    rule(
        "gitlab-ci",
        "GitLab CI job token",
        GITLAB,
        &["glcbt-"],
        Dotted,
        20,
        300,
    ),
    rule(
        "gitlab-trigger",
        "GitLab trigger token",
        GITLAB,
        &["glptt-"],
        Hex,
        40,
        40,
    ),
    rule(
        "gitlab-other",
        "GitLab token",
        GITLAB,
        &["glsoat-", "glft-", "glimt-"],
        Word,
        20,
        100,
    ),
    rule(
        "slack-bot",
        "Slack bot token",
        SLACK,
        &["xoxb-"],
        Word,
        30,
        100,
    ),
    rule(
        "slack-user",
        "Slack user token",
        SLACK,
        &["xoxp-", "xoxa-", "xoxr-", "xoxs-"],
        Word,
        30,
        200,
    ),
    rule(
        "slack-app",
        "Slack app token",
        SLACK,
        &["xapp-", "xoxe-", "xoxe."],
        Dotted,
        30,
        400,
    ),
    rule(
        "slack-webhook",
        "Slack webhook",
        SLACK,
        &[
            "https://hooks.slack.com/services/",
            "https://hooks.slack.com/workflows/",
        ],
        Path,
        30,
        200,
    ),
    rule(
        "stripe-secret",
        "Stripe secret key",
        STRIPE,
        &["sk_live_", "sk_test_"],
        Alnum,
        24,
        247,
    ),
    rule(
        "stripe-restricted",
        "Stripe restricted key",
        STRIPE,
        &["rk_live_", "rk_test_"],
        Alnum,
        24,
        247,
    ),
    rule(
        "stripe-webhook",
        "Stripe webhook secret",
        STRIPE,
        &["whsec_"],
        Base64,
        32,
        100,
    ),
    rule(
        "openai-project",
        "OpenAI project key",
        OPENAI,
        &["sk-proj-"],
        Word,
        40,
        250,
    ),
    rule(
        "openai-service",
        "OpenAI service or admin key",
        OPENAI,
        &["sk-svcacct-", "sk-admin-"],
        Word,
        40,
        250,
    ),
    rule(
        "openai-legacy",
        "OpenAI API key",
        OPENAI,
        &["sk-"],
        Alnum,
        48,
        48,
    ),
    rule(
        "anthropic",
        "Anthropic API key",
        "https://console.anthropic.com/settings/keys",
        &["sk-ant-"],
        Word,
        32,
        200,
    ),
    rule(
        "openrouter",
        "OpenRouter API key",
        "https://openrouter.ai/settings/keys",
        &["sk-or-v1-"],
        Hex,
        64,
        64,
    ),
    rule(
        "twilio-key",
        "Twilio API key",
        "https://console.twilio.com/",
        &["SK"],
        Hex,
        32,
        32,
    ),
    rule(
        "sendgrid",
        "SendGrid API key",
        "https://app.sendgrid.com/settings/api_keys",
        &["SG."],
        Dotted,
        66,
        66,
    )
    .checked(sendgrid),
    rule(
        "npm",
        "npm access token",
        "https://www.npmjs.com/settings/~/tokens",
        &["npm_"],
        Alnum,
        36,
        36,
    )
    .checked(crc_suffix),
    rule(
        "pypi",
        "PyPI upload token",
        "https://pypi.org/manage/account/token/",
        &["pypi-AgEIcHlwaS5vcmc"],
        Word,
        50,
        500,
    ),
    rule(
        "rubygems",
        "RubyGems API key",
        "https://rubygems.org/profile/api_keys",
        &["rubygems_"],
        Hex,
        48,
        48,
    ),
    rule(
        "nuget",
        "NuGet API key",
        "https://www.nuget.org/account/apikeys",
        &["oy2"],
        Alnum,
        43,
        43,
    ),
    rule(
        "clojars",
        "Clojars deploy token",
        "https://clojars.org/tokens",
        &["CLOJARS_"],
        Hex,
        60,
        60,
    ),
    rule(
        "docker-hub",
        "Docker Hub access token",
        "https://app.docker.com/settings",
        &["dckr_pat_", "dckr_oat_"],
        Word,
        27,
        40,
    ),
    rule(
        "artifactory",
        "Artifactory API key",
        "",
        &["AKCp8"],
        Alnum,
        64,
        80,
    ),
    rule(
        "sonarqube",
        "SonarQube token",
        "",
        &["sqp_", "squ_", "sqa_"],
        Hex,
        40,
        40,
    ),
    rule(
        "postman",
        "Postman API key",
        "https://go.postman.co/settings/me/api-keys",
        &["PMAK-"],
        Word,
        59,
        59,
    ),
    rule(
        "postman-access",
        "Postman access key",
        "https://go.postman.co/settings/me/api-keys",
        &["PMAT-"],
        Alnum,
        26,
        26,
    ),
    rule(
        "atlassian",
        "Atlassian API token",
        "https://id.atlassian.com/manage-profile/security/api-tokens",
        &["ATATT3"],
        Word,
        100,
        300,
    ),
    rule(
        "bitbucket",
        "Bitbucket app password",
        "https://bitbucket.org/account/settings/app-passwords/",
        &["ATBB"],
        Alnum,
        28,
        36,
    ),
    rule(
        "linear",
        "Linear API key",
        "https://linear.app/settings/api",
        &["lin_api_"],
        Alnum,
        40,
        40,
    ),
    rule(
        "notion",
        "Notion integration token",
        "https://www.notion.so/my-integrations",
        &["secret_", "ntn_"],
        Alnum,
        43,
        46,
    ),
    rule(
        "figma",
        "Figma access token",
        "https://www.figma.com/settings",
        &["figd_"],
        Word,
        40,
        60,
    ),
    rule(
        "airtable",
        "Airtable personal access token",
        "https://airtable.com/create/tokens",
        &["pat"],
        Dotted,
        79,
        79,
    )
    .checked(airtable),
    rule(
        "contentful",
        "Contentful management token",
        "https://app.contentful.com/account/profile/cma_tokens",
        &["CFPAT-"],
        Word,
        43,
        43,
    ),
    rule(
        "typeform",
        "Typeform token",
        "https://admin.typeform.com/user/tokens",
        &["tfp_"],
        Dotted,
        40,
        70,
    ),
    rule(
        "dropbox",
        "Dropbox access token",
        "https://www.dropbox.com/developers/apps",
        &["sl."],
        Word,
        130,
        2000,
    ),
    rule(
        "shopify",
        "Shopify access token",
        SHOPIFY,
        &["shpat_", "shpca_", "shppa_"],
        Hex,
        32,
        32,
    ),
    rule(
        "shopify-secret",
        "Shopify shared secret",
        SHOPIFY,
        &["shpss_"],
        Hex,
        32,
        32,
    ),
    rule(
        "square-token",
        "Square access token",
        "https://developer.squareup.com/apps",
        &["sq0atp-", "EAAAl"],
        Word,
        22,
        60,
    ),
    rule(
        "square-secret",
        "Square OAuth secret",
        "https://developer.squareup.com/apps",
        &["sq0csp-"],
        Word,
        43,
        43,
    ),
    rule(
        "braintree",
        "PayPal Braintree access token",
        "https://developer.paypal.com/dashboard/",
        &["access_token$production$"],
        Path,
        10,
        16,
    )
    .checked(braintree),
    rule(
        "shippo",
        "Shippo API token",
        "https://apps.goshippo.com/settings/api",
        &["shippo_live_", "shippo_test_"],
        Hex,
        40,
        40,
    ),
    rule(
        "easypost",
        "EasyPost API key",
        "https://app.easypost.com/account/api-keys",
        &["EZAK", "EZTK"],
        Alnum,
        54,
        54,
    ),
    rule(
        "duffel",
        "Duffel API token",
        "https://app.duffel.com/",
        &["duffel_live_", "duffel_test_"],
        Word,
        43,
        43,
    ),
    rule(
        "mailgun",
        "Mailgun API key",
        "https://app.mailgun.com/settings/api_security",
        &["key-"],
        Hex,
        32,
        32,
    ),
    rule(
        "facebook",
        "Facebook access token",
        "https://developers.facebook.com/apps/",
        &["EAACEdEose0cBA"],
        Alnum,
        20,
        400,
    ),
    rule(
        "mapbox",
        "Mapbox secret token",
        "https://account.mapbox.com/access-tokens/",
        &["sk.eyJ"],
        Dotted,
        40,
        300,
    ),
    rule(
        "discord-webhook",
        "Discord webhook",
        "",
        &[
            "https://discord.com/api/webhooks/",
            "https://discordapp.com/api/webhooks/",
        ],
        Path,
        60,
        200,
    ),
    rule(
        "teams-webhook",
        "Microsoft Teams webhook",
        "",
        &["https://outlook.office.com/webhook/"],
        Path,
        60,
        300,
    ),
    rule(
        "zapier-webhook",
        "Zapier webhook",
        "https://zapier.com/app/zaps",
        &["https://hooks.zapier.com/hooks/catch/"],
        Path,
        10,
        100,
    ),
    rule(
        "google-chat-webhook",
        "Google Chat webhook",
        "",
        &["https://chat.googleapis.com/v1/spaces/"],
        Path,
        60,
        400,
    )
    .checked(google_chat),
    rule(
        "digitalocean",
        "DigitalOcean token",
        "https://cloud.digitalocean.com/account/api/tokens",
        &["dop_v1_", "doo_v1_", "dor_v1_"],
        Hex,
        64,
        64,
    ),
    rule(
        "heroku",
        "Heroku API key",
        "https://dashboard.heroku.com/account",
        &["HRKU-"],
        Word,
        36,
        60,
    ),
    rule(
        "netlify",
        "Netlify access token",
        "https://app.netlify.com/user/applications",
        &["nfp_"],
        Alnum,
        36,
        40,
    ),
    rule(
        "vercel-blob",
        "Vercel Blob token",
        "https://vercel.com/account/tokens",
        &["vercel_blob_rw_"],
        Word,
        30,
        100,
    ),
    rule(
        "fly",
        "Fly.io access token",
        "https://fly.io/user/personal_access_tokens",
        &["fo1_", "fm2_"],
        Base64,
        40,
        600,
    ),
    rule(
        "render",
        "Render API key",
        "https://dashboard.render.com/u/settings",
        &["rnd_"],
        Alnum,
        32,
        32,
    ),
    rule(
        "cloudflare-origin",
        "Cloudflare origin CA key",
        "https://dash.cloudflare.com/profile/api-tokens",
        &["v1.0-"],
        Word,
        171,
        171,
    ),
    rule(
        "supabase",
        "Supabase token",
        "https://supabase.com/dashboard/account/tokens",
        &["sbp_"],
        Hex,
        40,
        40,
    ),
    rule(
        "supabase-secret",
        "Supabase secret key",
        "https://supabase.com/dashboard/",
        &["sb_secret_"],
        Word,
        30,
        60,
    ),
    rule(
        "planetscale",
        "PlanetScale token",
        "https://app.planetscale.com/",
        &["pscale_tkn_", "pscale_pw_", "pscale_oauth_"],
        Dotted,
        32,
        64,
    ),
    rule("databricks", "Databricks token", "", &["dapi"], Hex, 32, 32),
    rule(
        "vault-token",
        "HashiCorp Vault token",
        "",
        &["hvs.", "hvb."],
        Word,
        90,
        300,
    ),
    rule(
        "doppler",
        "Doppler token",
        "https://dashboard.doppler.com/",
        &["dp.pt.", "dp.st.", "dp.ct."],
        Dotted,
        40,
        80,
    ),
    rule(
        "grafana-service",
        "Grafana service account token",
        "",
        &["glsa_"],
        Word,
        41,
        41,
    ),
    rule(
        "grafana-cloud",
        "Grafana Cloud token",
        "https://grafana.com/",
        &["glc_"],
        Base64,
        32,
        400,
    ),
    rule(
        "new-relic",
        "New Relic user key",
        "https://one.newrelic.com/api-keys",
        &["NRAK-"],
        Upper,
        27,
        27,
    ),
    rule(
        "sentry",
        "Sentry token",
        "https://sentry.io/settings/account/api/auth-tokens/",
        &["sntrys_", "sntryu_"],
        Base64,
        40,
        400,
    ),
    rule(
        "dynatrace",
        "Dynatrace token",
        "",
        &["dt0c01."],
        Dotted,
        80,
        100,
    ),
    rule(
        "hugging-face",
        "Hugging Face token",
        "https://huggingface.co/settings/tokens",
        &["hf_"],
        Alnum,
        34,
        40,
    ),
    rule(
        "replicate",
        "Replicate token",
        "https://replicate.com/account/api-tokens",
        &["r8_"],
        Alnum,
        37,
        37,
    ),
    rule(
        "groq",
        "Groq API key",
        "https://console.groq.com/keys",
        &["gsk_"],
        Alnum,
        52,
        52,
    ),
    rule(
        "perplexity",
        "Perplexity API key",
        "https://www.perplexity.ai/settings/api",
        &["pplx-"],
        Alnum,
        48,
        56,
    ),
    rule(
        "xai",
        "xAI API key",
        "https://console.x.ai/",
        &["xai-"],
        Alnum,
        80,
        80,
    ),
    rule(
        "age",
        "age secret key",
        "",
        &["AGE-SECRET-KEY-1"],
        Upper,
        58,
        58,
    ),
];

/// The key management page for this kind.
pub fn manage_page(id: &str) -> Option<&'static str> {
    let found = RULES.iter().find(|rule| rule.id == id);
    let page = found.map(|rule| rule.manage).or(match id {
        "telegram-bot" => Some("https://t.me/BotFather"),
        "discord-bot" => Some("https://discord.com/developers/applications"),
        "azure-ad-secret" => Some(AZURE),
        "azure-devops" => Some("https://dev.azure.com/"),
        "terraform" => Some("https://app.terraform.io/app/settings/tokens"),
        "mailchimp" => Some("https://admin.mailchimp.com/account/api/"),
        "firebase-server" => Some("https://console.firebase.google.com/"),
        _ => None,
    });
    page.filter(|page| !page.is_empty())
}

const BASE62: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const SUM: usize = 6;

/// GitHub and npm tokens end with a CRC32 of what precedes it, written in base 62.
pub fn crc_suffix(body: &str) -> Verdict {
    let Some((random, sum)) = body.split_at_checked(body.len().saturating_sub(SUM)) else {
        return Verdict::Likely;
    };
    let mut number = u64::from(crc32(random.as_bytes()));
    let mut expected = [b'0'; SUM];
    for place in expected.iter_mut().rev() {
        *place = BASE62[(number % 62) as usize];
        number /= 62;
    }
    if sum.as_bytes() == expected {
        Verdict::Sure
    } else {
        Verdict::Likely
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    let step = |crc: u32, _| (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
    !bytes
        .iter()
        .fold(!0u32, |crc, byte| (0..8).fold(crc ^ u32::from(*byte), step))
}

fn shaped(body: &str, separator: char, sizes: &[usize]) -> Verdict {
    let parts: Vec<usize> = body.split(separator).map(str::len).collect();
    if parts == sizes {
        Verdict::Sure
    } else {
        Verdict::No
    }
}

fn sendgrid(body: &str) -> Verdict {
    shaped(body, '.', &[22, 43])
}

fn airtable(body: &str) -> Verdict {
    shaped(body, '.', &[14, 64])
}

fn braintree(body: &str) -> Verdict {
    // The key part follows the third `$`; only the merchant code can be checked here.
    if body.chars().all(|c| c.is_ascii_alphanumeric()) {
        Verdict::Sure
    } else {
        Verdict::No
    }
}

fn google_chat(body: &str) -> Verdict {
    if body.contains("key=") && body.contains("token=") {
        Verdict::Sure
    } else {
        Verdict::No
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_many_kinds_and_their_ids_differ() {
        let mut ids: Vec<_> = RULES.iter().map(|rule| rule.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), RULES.len());
        assert!(ids.len() >= 60);
    }

    #[test]
    fn the_checksum_of_a_token_is_read() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        let random = "a".repeat(30);
        let mut number = u64::from(crc32(random.as_bytes()));
        let mut sum = vec![];
        for _ in 0..SUM {
            sum.push(BASE62[(number % 62) as usize] as char);
            number /= 62;
        }
        sum.reverse();
        let good = random.clone() + &sum.into_iter().collect::<String>();
        assert!(crc_suffix(&good) == Verdict::Sure);
        assert!(crc_suffix(&(random + "000000")) == Verdict::Likely);
    }
}
