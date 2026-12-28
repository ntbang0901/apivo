//! `s1post completion`: completion scripts for zsh, bash and fish, generated from the command declarations.

use crate::{
    args::Shell,
    reference::{CommandInfo, commands},
};

/// One place in the command tree: the words typed so far and what can come next.
struct Spot {
    path: String,
    /// (word, description)
    commands: Vec<(String, String)>,
    flags: Vec<(String, String)>,
}

fn spots(all: &[CommandInfo]) -> Vec<Spot> {
    let below = |path: &str| {
        let inside = |one: &&CommandInfo| match one.name.rsplit_once(' ') {
            Some((above, _)) => above == path,
            None => path.is_empty(),
        };
        let named = |one: &CommandInfo| {
            let last = one.name.rsplit(' ').next().unwrap_or_default();
            (last.to_owned(), one.about.clone())
        };
        all.iter().filter(inside).map(named).collect()
    };
    let mut found = vec![Spot {
        path: String::new(),
        commands: below(""),
        flags: vec![("--help".into(), "Print help".into())],
    }];
    found.extend(all.iter().map(|one| {
        let flags = one.args.iter().filter(|arg| !arg.positional);
        let mut flags: Vec<(String, String)> = flags
            .map(|arg| (arg.name.clone(), arg.help.clone()))
            .collect();
        flags.push(("--help".into(), "Print help".into()));
        Spot {
            path: one.name.clone(),
            commands: below(&one.name),
            flags,
        }
    }));
    found
}

/// One line, without characters that would break a single-quoted shell string.
fn short(text: &str) -> String {
    let line = text.split(['\n', '.']).next().unwrap_or_default();
    line.replace(['\'', ':', '\\'], " ")
}

pub fn script(shell: Shell) -> String {
    let spots = spots(&commands());
    match shell {
        Shell::Bash => bash(&spots),
        Shell::Zsh => zsh(&spots),
        Shell::Fish => fish(&spots),
    }
}

/// The real command paths, to tell subcommands from arguments.
fn known(spots: &[Spot]) -> String {
    let paths = spots.iter().filter(|spot| !spot.path.is_empty());
    let paths: Vec<_> = paths.map(|spot| format!("\"{}\"", spot.path)).collect();
    paths.join("|")
}

fn words(pairs: &[(String, String)]) -> String {
    let words: Vec<_> = pairs.iter().map(|(word, _)| word.as_str()).collect();
    words.join(" ")
}

fn bash(spots: &[Spot]) -> String {
    let cases: String = spots
        .iter()
        .map(|spot| {
            format!(
                "        \"{}\") commands=\"{}\"; flags=\"{}\" ;;\n",
                spot.path,
                words(&spot.commands),
                words(&spot.flags)
            )
        })
        .collect();
    format!(
        r#"# s1post completion bash
_s1post() {{
    local cur="${{COMP_WORDS[COMP_CWORD]}}" path="" next commands="" flags="" i
    for ((i = 1; i < COMP_CWORD; i++)); do
        [[ ${{COMP_WORDS[i]}} == -* ]] && continue
        next="${{path:+$path }}${{COMP_WORDS[i]}}"
        case "$next" in
        {known}) path="$next" ;;
        esac
    done
    case "$path" in
{cases}    esac
    if [[ $cur == -* ]]; then
        COMPREPLY=($(compgen -W "$flags" -- "$cur"))
    else
        COMPREPLY=($(compgen -W "$commands" -- "$cur"))
    fi
}}
complete -o default -F _s1post s1post
"#,
        known = known(spots)
    )
}

fn zsh(spots: &[Spot]) -> String {
    let list = |pairs: &[(String, String)]| {
        let items = pairs
            .iter()
            .map(|(word, about)| format!("'{word}:{}'", short(about)));
        items.collect::<Vec<_>>().join(" ")
    };
    let cases: String = spots
        .iter()
        .map(|spot| {
            format!(
                "        (\"{}\") commands=({}); flags=({}) ;;\n",
                spot.path,
                list(&spot.commands),
                list(&spot.flags)
            )
        })
        .collect();
    format!(
        r#"#compdef s1post
_s1post() {{
    local path_="" next i
    local -a commands flags
    for ((i = 2; i < CURRENT; i++)); do
        [[ ${{words[i]}} == -* ]] && continue
        next="${{path_:+$path_ }}${{words[i]}}"
        case $next in
        ({known}) path_=$next ;;
        esac
    done
    case $path_ in
{cases}    esac
    if [[ $PREFIX == -* ]]; then
        _describe 'option' flags
    elif (( ${{#commands}} )); then
        _describe 'command' commands
    else
        _files
    fi
}}
if [[ $funcstack[1] == _s1post ]]; then
    _s1post "$@"
else
    compdef _s1post s1post
fi
"#,
        known = known(spots)
    )
}

fn fish(spots: &[Spot]) -> String {
    let mut out = format!(
        r#"# s1post completion fish
function __s1post_at
    set -l path
    for word in (commandline -opc)[2..-1]
        string match -q -- '-*' $word; and continue
        set -l next (string join ' ' $path $word)
        switch "$next"
            case {known}
                set path $next
        end
    end
    test "$path" = "$argv[1]"
end
"#,
        known = known(spots).replace('|', " ")
    );
    for spot in spots {
        let when = format!("-n '__s1post_at \"{}\"'", spot.path);
        for (word, about) in &spot.commands {
            out += &format!(
                "complete -c s1post {when} -f -a {word} -d '{}'\n",
                short(about)
            );
        }
        for (flag, about) in &spot.flags {
            let long = flag.trim_start_matches("--");
            out += &format!(
                "complete -c s1post {when} -l {long} -d '{}'\n",
                short(about)
            );
        }
    }
    out
}
