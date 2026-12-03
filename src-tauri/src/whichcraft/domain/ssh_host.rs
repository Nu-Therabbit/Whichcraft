//! New `Host` blocks: field rules, placement, removal, and the SSH URLs of Git remotes. Pure text.
use super::{configuration::SshRemoteSuggestion, configuration_document::parse_document};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, ops::Range};

/// A rule one form field broke. The form shows the message at that field.
#[derive(Debug, PartialEq, Eq)]
pub struct FieldError {
    /// The field's name as the intent spells it.
    pub field: &'static str,
    pub message: String,
}
impl std::fmt::Display for FieldError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.field, self.message)
    }
}
fn field_error(field: &'static str, message: impl Into<String>) -> FieldError {
    FieldError {
        field,
        message: message.into(),
    }
}

/// The form as typed.
pub struct HostForm<'a> {
    pub host: &'a str,
    pub host_name: &'a str,
    pub user: &'a str,
    pub port: &'a str,
    pub identity_file: &'a str,
    pub identities_only: bool,
}

/// A block whose every value obeys the field rules.
#[derive(Debug, PartialEq, Eq)]
pub struct NewHost {
    pub names: Vec<String>,
    pub host_name: Option<String>,
    pub user: Option<String>,
    pub port: Option<u16>,
    pub identity_file: String,
    pub identities_only: bool,
}

fn forbidden(field: &'static str, value: &str) -> Result<(), FieldError> {
    if value.contains(['"', '\r', '\n', '\0']) {
        return Err(field_error(
            field,
            "Double quotes, line breaks and NUL are not accepted",
        ));
    }
    if value.starts_with('#') {
        return Err(field_error(field, "A value cannot start with #"));
    }
    Ok(())
}

/// One unquoted word. A single quote opens a quoted string to OpenSSH, which then refuses the
/// whole file when it is left open.
fn word(field: &'static str, value: &str) -> Result<(), FieldError> {
    forbidden(field, value)?;
    if value.contains(char::is_whitespace) {
        return Err(field_error(field, "Enter one value without spaces"));
    }
    if value.contains('\'') || value.contains(char::is_control) {
        return Err(field_error(
            field,
            "Single quotes and control characters are not accepted",
        ));
    }
    Ok(())
}

pub fn host_name_rules(name: &str) -> Result<(), FieldError> {
    word("host", name)?;
    if name.contains(['*', '?', '!']) {
        return Err(field_error("host", "Wildcards and ! are not accepted"));
    }
    Ok(())
}

fn optional(field: &'static str, value: &str) -> Result<Option<String>, FieldError> {
    forbidden(field, value)?;
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    word(field, value)?;
    Ok(Some(value.to_owned()))
}

pub fn validate(form: &HostForm<'_>) -> Result<NewHost, FieldError> {
    forbidden("host", form.host)?;
    let mut names: Vec<String> = vec![];
    for name in form.host.split_whitespace() {
        host_name_rules(name)?;
        if names.iter().any(|n| n == name) {
            return Err(field_error("host", format!("{name} is listed twice")));
        }
        names.push(name.to_owned());
    }
    if names.is_empty() {
        return Err(field_error("host", "Enter at least one host name"));
    }
    let host_name = optional("hostName", form.host_name)?;
    let user = optional("user", form.user)?;
    let port = match optional("port", form.port)? {
        None => None,
        Some(text) => Some(
            text.bytes()
                .all(|b| b.is_ascii_digit())
                .then(|| text.parse::<u16>().ok())
                .flatten()
                .filter(|port| *port > 0)
                .ok_or_else(|| field_error("port", "Enter a number from 1 to 65535"))?,
        ),
    };
    forbidden("identityFile", form.identity_file)?;
    if form.identity_file.is_empty() {
        return Err(field_error("identityFile", "Choose an existing key file"));
    }
    if form.identity_file.contains('%') || form.identity_file.contains("${") {
        return Err(field_error("identityFile", "% and ${ are not accepted"));
    }
    let host = NewHost {
        names,
        host_name,
        user,
        port,
        identity_file: form.identity_file.to_owned(),
        identities_only: form.identities_only,
    };
    host.reads_back()?;
    Ok(host)
}

impl NewHost {
    /// Each directive as its form field, keyword and value.
    fn directives(&self) -> Vec<(&'static str, &'static str, String)> {
        let mut result = vec![("host", "Host", self.names.join(" "))];
        if let Some(value) = &self.host_name {
            result.push(("hostName", "HostName", value.clone()));
        }
        if let Some(value) = &self.user {
            result.push(("user", "User", value.clone()));
        }
        if let Some(value) = self.port {
            result.push(("port", "Port", value.to_string()));
        }
        // Inside quotes OpenSSH reads `\\` as one backslash, which would cut a network path short.
        let identity = if self.identity_file.starts_with(r"\\") {
            self.identity_file.replace('\\', "/")
        } else {
            self.identity_file.clone()
        };
        result.push(("identityFile", "IdentityFile", identity));
        result.push((
            "identitiesOnly",
            "IdentitiesOnly",
            if self.identities_only { "yes" } else { "no" }.into(),
        ));
        result
    }
    pub fn lines(&self) -> Vec<String> {
        self.directives()
            .into_iter()
            .map(|(field, keyword, value)| match field {
                "host" => format!("{keyword} {value}"),
                "identityFile" => format!("    {keyword} \"{value}\""),
                _ => format!("    {keyword} {value}"),
            })
            .collect()
    }
    /// Every line must read back as the value typed, so a `#` or `=` in an unlucky place cannot
    /// silently change what is written. OpenSSH also reads `\\` and `\'` as the second character
    /// alone, which the app's own parser does not.
    fn reads_back(&self) -> Result<(), FieldError> {
        for ((field, _, value), line) in self.directives().into_iter().zip(self.lines()) {
            let syntax = parse_document(&line, true);
            if !syntax.editable
                || syntax.directives.first().map(|d| &d.value) != Some(&value)
                || value.contains(r"\\")
                || value.contains(r"\'")
            {
                return Err(field_error(
                    field,
                    "SSH config cannot hold this value as written",
                ));
            }
        }
        Ok(())
    }
}

/// The inserted text, kept apart so Undo can take back exactly what is still there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InsertedBlock {
    /// A line break given to a file that had none at its end.
    pub terminator: String,
    /// A blank line added above the block.
    pub separator: String,
    /// The block's own lines, each with its line break.
    pub body: String,
    /// A blank line added below the block.
    pub trailer: String,
}
impl InsertedBlock {
    pub fn text(&self) -> String {
        [
            &*self.terminator,
            &self.separator,
            &self.body,
            &self.trailer,
        ]
        .concat()
    }
}

#[derive(Debug)]
pub struct Insertion {
    pub text: String,
    pub block: InsertedBlock,
    /// Line numbers, from 1, of the block's first and last line.
    pub first_line: usize,
    pub last_line: usize,
}

const BOM: char = '\u{feff}';

/// SSH keeps the first value it finds, so the block goes before the first `Match` or wildcard
/// `Host`, above the comment lines attached to it; without one it goes at the end.
pub fn insert_block(text: &str, lines: &[String]) -> Insertion {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let anchor = parse_document(text, true)
        .directives
        .iter()
        .find(|d| d.key == "match" || d.key == "host" && d.value.contains(['*', '?']))
        .map(|d| d.line);
    let physical = text.split_inclusive('\n').collect::<Vec<_>>();
    let offset = match anchor {
        None => text.len(),
        Some(line) => {
            let mut index = line - 1;
            while index > 0
                && physical[index - 1]
                    .trim_start_matches(BOM)
                    .trim_start()
                    .starts_with('#')
            {
                index -= 1;
            }
            let offset = physical[..index].iter().map(|l| l.len()).sum();
            if offset == 0 && text.starts_with(BOM) {
                BOM.len_utf8()
            } else {
                offset
            }
        }
    };
    let (before, after) = text.split_at(offset);
    let content = before.trim_start_matches(BOM);
    let terminator = if !content.is_empty() && !content.ends_with('\n') {
        newline
    } else {
        ""
    };
    let last = content.strip_suffix('\n').unwrap_or(content);
    let last = last.rsplit('\n').next().unwrap_or(last);
    let separator = if last.trim().is_empty() { "" } else { newline };
    let trailer = match after.split('\n').next() {
        Some(next) if !after.is_empty() && !next.trim().is_empty() => newline,
        _ => "",
    };
    let block = InsertedBlock {
        terminator: terminator.into(),
        separator: separator.into(),
        body: lines.iter().map(|l| format!("{l}{newline}")).collect(),
        trailer: trailer.into(),
    };
    let head = [before, terminator, separator].concat();
    let first_line = head.matches('\n').count() + 1;
    Insertion {
        text: [before, &block.text(), after].concat(),
        first_line,
        last_line: first_line + lines.len() - 1,
        block,
    }
}

/// The span to remove so that only the added block goes, or why it cannot safely go.
pub fn locate_block(text: &str, block: &InsertedBlock) -> Result<Range<usize>, &'static str> {
    let starts_line = |position: usize| {
        position == 0
            || text[..position].ends_with('\n')
            || position == BOM.len_utf8() && text.starts_with(BOM)
    };
    let mut found = text
        .match_indices(&block.body)
        .filter(|(position, _)| starts_line(*position))
        .map(|(position, body)| position..position + body.len())
        .collect::<Vec<_>>();
    // An editor may drop the line break at the very end of the file.
    let unterminated = block.body.trim_end_matches(['\r', '\n']);
    if text.ends_with(unterminated) && starts_line(text.len() - unterminated.len()) {
        found.push(text.len() - unterminated.len()..text.len());
    }
    let mut span = match found.as_slice() {
        [] => return Err("the added Host block was changed or removed"),
        [span] => span.clone(),
        _ => return Err("the added Host block appears more than once"),
    };
    // Removing the block would hand any line still under it to the block above.
    let next = text[span.end..]
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'));
    if let Some(line) = next {
        let keyword = line
            .split(|c: char| c.is_whitespace() || c == '=')
            .next()
            .unwrap_or("");
        if !keyword.eq_ignore_ascii_case("host") && !keyword.eq_ignore_ascii_case("match") {
            return Err("lines were added under the new Host block");
        }
    }
    if !block.separator.is_empty()
        && text[..span.start]
            .strip_suffix(&block.separator)
            .is_some_and(|rest| rest.ends_with('\n'))
    {
        span.start -= block.separator.len();
    }
    if !block.trailer.is_empty() && text[span.end..].starts_with(&block.trailer) {
        span.end += block.trailer.len();
    }
    if !block.terminator.is_empty()
        && span.end == text.len()
        && text[..span.start].ends_with(&block.terminator)
    {
        span.start -= block.terminator.len();
    }
    Ok(span)
}

#[derive(Debug, PartialEq, Eq)]
pub struct SshUrl {
    pub host: String,
    pub user: Option<String>,
    pub port: Option<u16>,
}

/// The destination of a remote URL Git reaches over SSH: `ssh://` and its two aliases, or the
/// scp form `[user@]host:path`. Other transports, local paths and bracketed IPv6 give nothing.
pub fn ssh_url(url: &str) -> Option<SshUrl> {
    let (authority, port) = if let Some((scheme, rest)) = url.split_once("://") {
        if !["ssh", "git+ssh", "ssh+git"].contains(&scheme) {
            return None;
        }
        let authority = rest.split('/').next()?;
        let host_start = authority.rfind('@').map_or(0, |at| at + 1);
        match authority[host_start..].split_once(':') {
            Some((host, port)) => {
                let port = match port {
                    "" => None,
                    text => Some(text.parse::<u16>().ok().filter(|p| *p > 0)?),
                };
                (&authority[..host_start + host.len()], port)
            }
            None => (authority, None),
        }
    } else {
        let (authority, path) = url.split_once(':')?;
        // A slash before the colon makes it a local path; a second colon, a remote helper.
        if path.is_empty() || path.starts_with(':') || authority.contains(['/', '\\']) {
            return None;
        }
        // A single letter without a user is a drive.
        if authority.len() == 1 && authority.bytes().all(|b| b.is_ascii_alphabetic()) {
            return None;
        }
        (authority, None)
    };
    if authority.contains(['[', ']']) {
        return None;
    }
    let (user, host) = match authority.rsplit_once('@') {
        Some((user, host)) => (Some(user), host),
        None => (None, authority),
    };
    if host.is_empty()
        || host.starts_with('-')
        || host.contains('%')
        || host_name_rules(host).is_err()
    {
        return None;
    }
    let user = user
        .filter(|u| !u.is_empty() && !u.contains(['%', '@', ':']) && word("user", u).is_ok())
        .map(str::to_owned);
    Some(SshUrl {
        host: host.into(),
        user,
        port,
    })
}

/// One suggestion per SSH host the remotes use and no `Host` line names. Remotes that disagree on
/// the user or port leave that field empty, since either one's value could break the other.
/// OpenSSH matches `Host` lines against the destination as typed, so spelling is kept.
pub fn remote_suggestions<'a>(
    remotes: impl IntoIterator<Item = (&'a str, &'a str)>,
    configured: &HashSet<String>,
) -> Vec<SshRemoteSuggestion> {
    let mut result: Vec<SshRemoteSuggestion> = vec![];
    for (name, url) in remotes {
        let Some(found) = ssh_url(url) else {
            continue;
        };
        if configured.contains(&found.host) {
            continue;
        }
        match result.iter_mut().find(|s| s.host == found.host) {
            None => result.push(SshRemoteSuggestion {
                host: found.host,
                user: found.user,
                port: found.port,
                remotes: vec![name.to_owned()],
            }),
            Some(suggestion) => {
                if suggestion.user != found.user {
                    suggestion.user = None;
                }
                if suggestion.port != found.port {
                    suggestion.port = None;
                }
                if !suggestion.remotes.iter().any(|r| r == name) {
                    suggestion.remotes.push(name.to_owned());
                }
            }
        }
    }
    result
}
