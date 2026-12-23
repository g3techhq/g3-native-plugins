//! File names and MIME types made safe for every place a file can land: a
//! phone's shared storage, a browser's downloads, Windows, a mail attachment.

/// The longest name handed over, in bytes. File systems stop at 255, and a
/// save dialog may add " (1)" of its own.
const LONGEST: usize = 180;

/// What an app may call a file whose title has nothing usable in it.
const UNNAMED: &str = "file";

/// Characters some system refuses in a file name, or reads as a path.
const fn is_refused(c: char) -> bool {
    matches!(c, '/' | '\\' | ':' | '*' | '?' | '<' | '>' | '|')
}

/// Invisible characters that only serve to disguise a name: the direction
/// overrides, zero-width spaces and byte order marks. The zero-width joiners
/// stay, since Persian, Indic scripts and emoji are spelled with them.
const fn is_disguise(c: char) -> bool {
    matches!(
        c,
        '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2069}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}'
    )
}

/// Characters that belong to the one before them, so a cut must not leave
/// them, or a joiner, at its edge.
const fn continues(c: char) -> bool {
    matches!(
        c,
        '\u{300}'..='\u{36f}' | '\u{200c}' | '\u{200d}' | '\u{20d0}'..='\u{20ff}'
            | '\u{3099}' | '\u{309a}' | '\u{fe00}'..='\u{fe0f}' | '\u{1f3fb}'..='\u{1f3ff}'
    )
}

/// `name` as every system accepts it: letters of any script stay, slashes and
/// the characters Windows refuses become `-`, double quotes become single, and
/// a long name is cut before its extension.
pub(crate) fn safe_file_name(name: &str) -> String {
    let mut clean = String::with_capacity(name.len());
    for c in name.chars() {
        let c = match c {
            _ if is_disguise(c) => continue,
            '"' => '\'',
            _ if is_refused(c) => '-',
            _ if c.is_whitespace() || c.is_control() => ' ',
            _ => c,
        };
        if c != ' ' || !clean.ends_with(' ') {
            clean.push(c);
        }
    }
    // Windows drops trailing dots and spaces, and a leading dot hides the file.
    let (stem, extension) = split_extension(clean.trim_end_matches(['.', ' ']));
    let stem = cut(
        stem.trim_start_matches(['.', ' ']),
        LONGEST - extension.len(),
    );
    let stem = if stem.trim_matches(['-', ' ', '.']).is_empty() {
        UNNAMED
    } else {
        stem
    };
    let reserved = if is_reserved(stem) { "_" } else { "" };
    format!("{reserved}{stem}{extension}")
}

/// The name and its extension, dot included. Only something that looks like
/// an extension is one: "No. 5 in B" has none.
fn split_extension(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(dot) => {
            let extension = &name[dot + 1..];
            let is_extension = (1..=16).contains(&extension.len())
                && extension.bytes().all(|b| b.is_ascii_alphanumeric());
            if is_extension {
                name.split_at(dot)
            } else {
                (name, "")
            }
        }
        None => (name, ""),
    }
}

/// At most `longest` bytes of `text`, ending on a whole character.
fn cut(text: &str, longest: usize) -> &str {
    if text.len() <= longest {
        return text.trim_end_matches(['.', ' ']);
    }
    let mut end = longest;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    // Back over a character the cut would split: "e" and its accent, a family
    // emoji and its joiners.
    while text[end..].chars().next().is_some_and(continues) || text[..end].ends_with('\u{200d}') {
        match text[..end].char_indices().next_back() {
            Some((start, _)) => end = start,
            None => break,
        }
    }
    text[..end].trim_end_matches(['.', ' '])
}

/// Names Windows keeps for devices, whatever the extension.
fn is_reserved(stem: &str) -> bool {
    let base = stem.split('.').next().unwrap_or_default().trim_end();
    let upper = base.to_ascii_uppercase();
    matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (upper.len() == 4
            && (upper.starts_with("COM") || upper.starts_with("LPT"))
            && upper.ends_with(|c: char| c.is_ascii_digit() && c != '0'))
}

/// `mime` as `type/subtype` in lower case, without parameters: a share sheet
/// matches it literally. Anything else is a plain run of bytes.
pub(crate) fn safe_mime(mime: &str) -> String {
    let bare = mime.split(';').next().unwrap_or_default().trim();
    let is_token = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"!#$&-^_.+".contains(&b))
    };
    match bare.split_once('/') {
        Some((kind, subtype)) if is_token(kind) && is_token(subtype) => bare.to_ascii_lowercase(),
        _ => "application/octet-stream".into(),
    }
}
