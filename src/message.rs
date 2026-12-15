//! Conventional Commits 1.0.0 messages: header parsing, the problems checked
//! before committing, the automatic fix, and the composition of a new message.

/// The first line of a message: `type(scope)!: description`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    /// The type as written; it may carry stray spaces.
    pub kind: String,
    /// The text between the parentheses, when there are parentheses.
    pub scope: Option<String>,
    /// Whether the `!` breaking-change marker is present.
    pub breaking: bool,
    /// The text after the colon, with one leading space removed.
    pub description: String,
    /// Whether the colon is directly followed by a space.
    pub space_after_colon: bool,
}

const HEADER_FORMAT: &str = "the header must be `type(scope): description`";

/// Parses the header line of a commit message.
pub fn parse_header(line: &str) -> Result<Header, String> {
    let colon = line.find(':').ok_or(HEADER_FORMAT)?;
    let (head, tail) = (&line[..colon], &line[colon + 1..]);
    let space_after_colon = tail.starts_with(' ');
    let description = tail.strip_prefix(' ').unwrap_or(tail).to_string();

    let (head, breaking) = match head.strip_suffix('!') {
        Some(rest) => (rest, true),
        None => (head, false),
    };
    let (kind, scope) = match head.strip_suffix(')') {
        Some(rest) => {
            let open = rest.find('(').ok_or(HEADER_FORMAT)?;
            (&rest[..open], Some(rest[open + 1..].to_string()))
        }
        None => (head, None),
    };

    let trimmed = kind.trim();
    if trimmed.is_empty() || trimmed.contains(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | '!')) {
        return Err(HEADER_FORMAT.to_string());
    }

    Ok(Header {
        kind: kind.to_string(),
        scope,
        breaking,
        description,
        space_after_colon,
    })
}

/// The problems that keep `message` from following Conventional Commits.
/// Empty for an empty message (the IDE checks that itself) and for a conforming one.
pub fn lint(message: &str) -> Vec<String> {
    let mut lines = message.lines();
    let Some(first) = lines.next().filter(|line| !line.trim().is_empty()) else {
        return Vec::new();
    };
    let header = match parse_header(first) {
        Ok(header) => header,
        Err(problem) => return vec![problem],
    };

    let mut problems = Vec::new();
    if header.kind.trim() != header.kind {
        problems.push("Remove the spaces around the type.".to_string());
    }
    match header.scope.as_deref() {
        Some(scope) if scope.trim().is_empty() => problems.push("Remove the empty scope `()`.".to_string()),
        Some(scope) if scope.contains(char::is_whitespace) => {
            problems.push("The scope must not contain spaces.".to_string())
        }
        _ => {}
    }
    if !header.space_after_colon {
        problems.push("Add a space after the colon.".to_string());
    } else if header.description.starts_with(char::is_whitespace) {
        problems.push("Remove the extra spaces after the colon.".to_string());
    }
    if header.description.trim().is_empty() {
        problems.push("The description is empty.".to_string());
    }
    if let Some(second) = lines.next()
        && !second.trim().is_empty()
    {
        problems.push("Separate the body from the header with a blank line.".to_string());
    }
    problems
}

/// `message` with its header normalised and a blank line before the body, or
/// `None` when the header cannot be read or has no description.
pub fn fix(message: &str) -> Option<String> {
    let mut lines = message.lines();
    let first = lines.next().filter(|line| !line.trim().is_empty())?;
    let header = parse_header(first).ok()?;
    let description = header.description.trim();
    if description.is_empty() {
        return None;
    }

    let scope = header
        .scope
        .as_deref()
        .and_then(normalize_scope)
        .map(|scope| format!("({scope})"))
        .unwrap_or_default();
    let bang = if header.breaking { "!" } else { "" };
    let header_line = format!("{}{scope}{bang}: {description}", header.kind.trim());

    // Keep the body and footers as they are, minus the blank lines around them.
    let rest: Vec<&str> = lines.map(str::trim_end).collect();
    let start = rest.iter().position(|line| !line.is_empty()).unwrap_or(rest.len());
    let end = rest.iter().rposition(|line| !line.is_empty()).map_or(start, |index| index + 1);
    let body = rest[start..end].join("\n");

    Some(if body.is_empty() {
        header_line
    } else {
        format!("{header_line}\n\n{body}")
    })
}

/// The parts of a new message, as the builder collects them.
pub struct Draft<'a> {
    pub kind: &'a str,
    pub scope: Option<&'a str>,
    pub breaking: bool,
    pub subject: &'a str,
    pub body: &'a str,
    /// Footer token and its value; left out when the value is empty.
    pub footer: Option<(&'a str, &'a str)>,
}

/// Renders a new message from its parts.
pub fn compose(draft: &Draft) -> String {
    let scope = draft
        .scope
        .and_then(normalize_scope)
        .map(|scope| format!("({scope})"))
        .unwrap_or_default();
    let bang = if draft.breaking { "!" } else { "" };
    let mut message = format!("{}{scope}{bang}: {}", draft.kind.trim(), draft.subject.trim());

    let body = draft.body.trim();
    if !body.is_empty() {
        message.push_str("\n\n");
        message.push_str(body);
    }
    if let Some((token, value)) = draft.footer {
        let (token, value) = (token.trim(), value.trim());
        if !token.is_empty() && !value.is_empty() {
            message.push_str("\n\n");
            message.push_str(token);
            message.push_str(": ");
            message.push_str(value);
        }
    }
    message
}

/// A scope with its whitespace joined by `-`, or `None` when nothing is left.
fn normalize_scope(scope: &str) -> Option<String> {
    let joined = scope.split_whitespace().collect::<Vec<_>>().join("-");
    (!joined.is_empty()).then_some(joined)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_type_scope_breaking_and_description() {
        let header = parse_header("feat(ui)!: add button").unwrap();
        assert_eq!(header.kind, "feat");
        assert_eq!(header.scope.as_deref(), Some("ui"));
        assert!(header.breaking);
        assert_eq!(header.description, "add button");
        assert!(header.space_after_colon);
    }

    #[test]
    fn rejects_headers_without_a_type() {
        assert!(parse_header("no colon here").is_err());
        assert!(parse_header(": nothing").is_err());
        assert!(parse_header("fix me: spaces in the type").is_err());
        assert!(parse_header("feat(a:b): colon in scope").is_err());
    }

    #[test]
    fn conforming_messages_have_no_problems() {
        assert!(lint("feat(ui): add button").is_empty());
        assert!(lint("fix!: drop support\n\nlong story\n\nBREAKING CHANGE: gone").is_empty());
        assert!(lint("docs: fix typo\n\nRefs: 1a2b3c").is_empty());
        assert!(lint("").is_empty());
        assert!(lint("   \n").is_empty());
    }

    #[test]
    fn reports_format_problems() {
        assert_eq!(lint("feat:x"), vec!["Add a space after the colon."]);
        assert_eq!(lint("feat:  x"), vec!["Remove the extra spaces after the colon."]);
        assert_eq!(lint("feat(): x"), vec!["Remove the empty scope `()`."]);
        assert_eq!(lint("feat(my scope): x"), vec!["The scope must not contain spaces."]);
        assert_eq!(lint("feat (ui): x"), vec!["Remove the spaces around the type."]);
        assert_eq!(lint("feat: "), vec!["The description is empty."]);
        assert_eq!(lint("feat: x\nbody"), vec!["Separate the body from the header with a blank line."]);
        assert_eq!(lint("just some text").len(), 1);
    }

    #[test]
    fn fix_normalises_what_lint_reports() {
        assert_eq!(fix("feat:x\nbody").as_deref(), Some("feat: x\n\nbody"));
        assert_eq!(fix("feat(): x").as_deref(), Some("feat: x"));
        assert_eq!(fix("feat(my  scope)!:  add thing  ").as_deref(), Some("feat(my-scope)!: add thing"));
        assert_eq!(fix("feat (ui): x").as_deref(), Some("feat(ui): x"));
        assert_eq!(fix("feat: x\n\n\nbody  \n\n\n").as_deref(), Some("feat: x\n\nbody"));
        assert_eq!(fix("not a header"), None);
        assert_eq!(fix("feat: "), None);
        assert_eq!(fix(""), None);
    }

    #[test]
    fn fixed_messages_lint_clean() {
        for message in ["feat:x\nbody", "feat(): x", "feat(my scope):y", "feat (ui):  z\n\n\nRefs: 1"] {
            let fixed = fix(message).unwrap();
            assert!(lint(&fixed).is_empty(), "{fixed:?} still has problems: {:?}", lint(&fixed));
        }
    }

    #[test]
    fn composes_messages_with_optional_parts() {
        let plain = Draft {
            kind: "fix",
            scope: None,
            breaking: false,
            subject: " handle empty input ",
            body: "",
            footer: None,
        };
        assert_eq!(compose(&plain), "fix: handle empty input");

        let full = Draft {
            kind: "feat",
            scope: Some("core api"),
            breaking: true,
            subject: "replace parser",
            body: "Details here.",
            footer: Some(("Refs", "abc123")),
        };
        assert_eq!(
            compose(&full),
            "feat(core-api)!: replace parser\n\nDetails here.\n\nRefs: abc123"
        );

        let empty_footer = Draft {
            footer: Some(("Refs", "  ")),
            ..full
        };
        assert_eq!(compose(&empty_footer), "feat(core-api)!: replace parser\n\nDetails here.");
    }
}
