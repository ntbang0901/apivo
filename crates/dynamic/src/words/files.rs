//! Thư mục, phần mở rộng và kiểu file.

pub const DIRECTORIES: &str = "\
    /Applications|/Library|/System|/Users|/bin|/boot|/dev|/etc|/etc/defaults|/etc/ssl|\
    /home|/home/user|/lib|/media|/mnt|/opt|/opt/bin|/opt/share|/private/tmp|/private/var|\
    /proc|/root|/sbin|/srv|/sys|/tmp|/usr|/usr/bin|/usr/include|/usr/lib|/usr/local/bin|\
    /usr/local/share|/usr/sbin|/usr/share|/usr/src|/var|/var/cache|/var/lib|/var/log|\
    /var/mail|/var/run|/var/spool|/var/tmp";

pub const EXTENSIONS: &str = "\
    7z|aac|ai|apk|avi|bin|bmp|bz2|c|class|conf|css|csv|dmg|doc|docx|dot|dtd|eot|eps|epub|\
    exe|flac|flv|gif|gz|h|heic|htm|html|ico|ics|iso|jar|java|jpeg|jpg|js|json|kml|latex|\
    less|log|m3u8|md|mid|mkv|mov|mp3|mp4|mpeg|odp|ods|odt|ogg|otf|pdf|pem|png|ppt|pptx|\
    ps|psd|rar|rss|rtf|scss|sh|sql|svg|swf|tar|tiff|torrent|tsv|ttf|txt|vcf|wasm|wav|\
    webm|webp|wmv|woff|woff2|xls|xlsx|xml|xsl|yaml|zip";

pub const COMMON_EXTENSIONS: &str = "\
    gif|htm|html|jpeg|jpg|m1v|m2a|m2v|m4a|mp2|mp3|mp4|mpeg|mpg|pdf|png|shtml|wav";

pub const COMMON_TYPES: &str = "\
    application|audio|image|text|video";

pub const TYPES: &str = "\
    application|audio|chemical|font|image|message|model|multipart|text|video";

pub const MIME_TYPES: &str = "\
    application/atom+xml|application/epub+zip|application/gzip|application/java-archive|\
    application/javascript|application/json|application/ld+json|application/msword|\
    application/octet-stream|application/pdf|application/postscript|application/rtf|\
    application/sql|application/vnd.apple.mpegurl|application/vnd.ms-excel|\
    application/vnd.ms-powerpoint|application/vnd.oasis.opendocument.text|\
    application/vnd.openxmlformats-officedocument.spreadsheetml.sheet|application/wasm|\
    application/x-7z-compressed|application/x-bzip2|application/x-sh|application/x-tar|\
    application/x-www-form-urlencoded|application/xhtml+xml|application/xml|\
    application/zip|audio/aac|audio/flac|audio/midi|audio/mp4|audio/mpeg|audio/ogg|\
    audio/wav|chemical/x-pdb|font/collection|font/otf|font/ttf|font/woff|font/woff2|\
    image/avif|image/bmp|image/gif|image/heic|image/jpeg|image/png|image/svg+xml|\
    image/tiff|image/webp|message/http|message/rfc822|model/gltf+json|model/obj|\
    model/stl|multipart/form-data|multipart/mixed|text/calendar|text/css|text/csv|\
    text/html|text/markdown|text/plain|text/vcard|text/xml|video/mp4|video/mpeg|\
    video/ogg|video/quicktime|video/webm|video/x-msvideo";
