//! Technical, database and network words.

pub const ABBREVIATIONS: &str = "\
    API|CPU|CSS|CSV|DNS|DOM|FTP|GPU|GPS|HTML|HTTP|IP|JSON|JWT|LAN|LED|NFC|PDF|PNG|RAM|\
    RPC|SDK|SMS|SMTP|SQL|SSD|SSH|SSL|TCP|TLS|UDP|URL|USB|VPN|XML|YAML";

pub const ADJECTIVES: &str = "\
    analog|automatic|backup|binary|bluetooth|bootable|cached|cross-platform|digital|\
    embedded|external|high speed|idle|local|mobile|modular|offline|open-source|optical|\
    portable|primary|remote|secondary|virtual|wireless";

pub const NOUNS: &str = "\
    adapter|antenna|array|backup|battery|buffer|cable|circuit|cluster|compiler|container|\
    database|disk|display|driver|firewall|hard drive|kernel|keyboard|modem|monitor|\
    packet|printer|processor|protocol|proxy|router|scanner|sensor|server|socket|switch|\
    terminal|thread";

pub const VERBS: &str = "\
    back up|boot|calibrate|compile|compress|configure|copy|debug|decode|deploy|encrypt|\
    index|install|migrate|monitor|patch|ping|reboot|reset|restore|route|scan|sync|test|\
    update|upload";

pub const ING_VERBS: &str = "\
    backing up|booting|calibrating|compiling|compressing|configuring|copying|debugging|\
    decoding|deploying|encrypting|indexing|installing|migrating|monitoring|patching|\
    pinging|rebooting|resetting|restoring|routing|scanning|syncing|testing|updating|\
    uploading";

pub const PHRASES: &str = "\
    Before you {verb} the {noun}, {verb} the {adjective} {abbreviation} {noun}!|\
    If the {adjective} {noun} fails, {verb} the {abbreviation} {noun} instead!|\
    Let's {verb} the {abbreviation} {noun} and {verb} the {adjective} {noun}!|\
    Never {verb} the {noun} while someone is {ing} the {adjective} {abbreviation} {noun}!|\
    Only the {adjective} {abbreviation} {noun} knows how to {verb} the {noun}!|\
    Stop {ing} the {noun}, the {abbreviation} {noun} is still {adjective}!|\
    The {abbreviation} {noun} needs {ing}, but the {adjective} {noun} comes first!|\
    Without the {adjective} {noun} nobody can {verb} the {abbreviation} {noun}!";

pub const DB_COLUMNS: &str = "\
    address|amount|avatar|category|city|comment|country|createdAt|deletedAt|description|\
    email|id|isActive|name|password|phone|price|quantity|slug|status|title|token|\
    updatedAt|userId";

pub const DB_TYPES: &str = "\
    bigint|binary|bit|blob|boolean|char|date|datetime|decimal|double|enum|float|geometry|\
    int|json|mediumint|point|real|serial|smallint|text|time|timestamp|tinyint|varchar";

pub const DB_COLLATIONS: &str = "\
    ascii_bin|ascii_general_ci|latin1_bin|latin1_swedish_ci|utf8_bin|utf8_general_ci|\
    utf8_unicode_ci|utf8mb4_bin|utf8mb4_unicode_ci";

pub const DB_ENGINES: &str = "\
    InnoDB|MyISAM|MEMORY|CSV|BLACKHOLE|ARCHIVE";

pub const EMAIL_PROVIDERS: &str = "\
    gmail.com|yahoo.com|hotmail.com";

pub const DOMAIN_SUFFIXES: &str = "\
    com|net|org|info|biz|name";
