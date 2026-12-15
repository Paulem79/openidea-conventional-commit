//! Conventional Commit for OpenIDEA.
//!
//! Port of lppedd's idea-conventional-commit (MIT) for OpenIDEA:
//! - a before-commit check of the message format (Conventional Commits 1.0.0),
//! - a guided builder that composes the message from the commit types, scopes
//!   and footers (`compose`), shown in the commit message toolbar,
//! - a command that fixes the header of the message in place (`fix`),
//! - custom types, scopes and footers from `conventionalcommit.json` at the project root.

pub mod message;
pub mod tokens;

use openidea_plugin::commit::{CommitChecks, CommitProblem};
use openidea_plugin::{CommitDraft, Error, Invocation, NotificationLevel, PickItem, Plugin, Project, host, register_plugin};

use crate::message::Draft;
use crate::tokens::{Token, Tokens};

const TITLE: &str = "Conventional Commit";
const TOKENS_FILE: &str = "conventionalcommit.json";
const CHECK_FORMAT: &str = "format";

/// Pick keys that are not token names.
const NONE: &str = "__none__";
const OTHER: &str = "__other__";

#[derive(Default)]
pub struct ConventionalCommitPlugin;

impl ConventionalCommitPlugin {
    /// The project's `conventionalcommit.json`, or the built-in tokens when the
    /// file is missing or unreadable. The second value is the reason a present
    /// file was not used.
    fn load_tokens(project: Option<&Project>) -> (Tokens, Option<String>) {
        let Some(project) = project else {
            return (Tokens::builtin(), None);
        };
        let Ok(root) = project.root() else {
            return (Tokens::builtin(), None);
        };
        let path = format!("{}/{TOKENS_FILE}", root.trim_end_matches(['/', '\\']));
        match project.read_file(&path) {
            Ok(text) => match Tokens::parse(&text) {
                Ok(tokens) => (tokens, None),
                Err(problem) => (Tokens::builtin(), Some(problem)),
            },
            Err(_) => (Tokens::builtin(), None),
        }
    }

    fn compose(&mut self, ctx: &Invocation) -> Result<Option<String>, Error> {
        let draft = pending_draft()?;
        let (tokens, invalid) = Self::load_tokens(ctx.project().as_ref());
        if let Some(problem) = invalid {
            host::notify(
                NotificationLevel::Warning,
                TITLE,
                &format!("{TOKENS_FILE} is invalid, the built-in tokens are used: {problem}"),
            );
        }

        let current = draft.message.lines().next().and_then(|line| message::parse_header(line).ok());

        let kind = pick_one("Commit type", &token_items(&tokens.types))?;
        let scopes: &[String] = tokens.find_type(&kind).map(|token| token.scopes.as_slice()).unwrap_or(&[]);
        let scope = if scopes.is_empty() {
            ask("Scope (leave empty for none)", current.as_ref().and_then(|h| h.scope.as_deref()))?
        } else {
            let mut items = vec![PickItem::new(NONE, "No scope")];
            items.extend(scopes.iter().map(|scope| PickItem::new(scope, scope)));
            items.push(PickItem::new(OTHER, "Other…"));
            match pick_one("Scope", &items)?.as_str() {
                NONE => String::new(),
                OTHER => ask("Scope", None)?,
                scope => scope.to_string(),
            }
        };

        let breaking = host::confirm(TITLE, "Is this a breaking change? It adds `!` after the type or scope.")?;

        let subject = ask(
            "Subject (short description)",
            current.as_ref().map(|h| h.description.trim()).filter(|s| !s.is_empty()),
        )?;
        if subject.trim().is_empty() {
            return Err(Error::Failed("The subject cannot be empty.".into()));
        }

        let body = host::input_multiline("Body (optional)", None)?.ok_or(Error::Cancelled)?;

        let mut footer_items = vec![PickItem::new(NONE, "No footer")];
        footer_items.extend(token_items(&tokens.footer_types));
        let footer = match pick_one("Footer", &footer_items)?.as_str() {
            NONE => None,
            token => Some((token.to_string(), ask(&format!("Value for {token}"), None)?)),
        };

        let text = message::compose(&Draft {
            kind: &kind,
            scope: Some(scope.as_str()),
            breaking,
            subject: &subject,
            body: &body,
            footer: footer.as_ref().map(|(token, value)| (token.as_str(), value.as_str())),
        });
        set_message(&draft, &text)?;

        let header = text.lines().next().unwrap_or_default();
        Ok(Some(format!("Commit message set to: {header}")))
    }

    fn fix(&mut self) -> Result<Option<String>, Error> {
        let draft = pending_draft()?;
        if draft.message.trim().is_empty() {
            return Err(Error::Failed("The commit message is empty.".into()));
        }
        let Some(fixed) = message::fix(&draft.message) else {
            return Err(Error::Failed(
                "Cannot fix this message automatically: the header must be `type(scope): description` with a description. Use Compose Message instead.".into(),
            ));
        };
        if fixed == draft.message {
            return Ok(Some("The commit message already follows Conventional Commits.".into()));
        }
        set_message(&draft, &fixed)?;
        Ok(Some("Commit message fixed.".into()))
    }
}

impl Plugin for ConventionalCommitPlugin {
    fn run_command(&mut self, id: &str, ctx: &Invocation, _arg: Option<&str>) -> Result<Option<String>, Error> {
        match id {
            "compose" => self.compose(ctx),
            "fix" => self.fix(),
            other => Err(Error::Failed(format!("unknown command: {other}"))),
        }
    }
}

impl CommitChecks for ConventionalCommitPlugin {
    fn check(&mut self, check: &str, draft: &CommitDraft, _ctx: &Invocation) -> Result<Vec<CommitProblem>, Error> {
        if check != CHECK_FORMAT {
            return Ok(Vec::new());
        }
        Ok(message::lint(&draft.message).into_iter().map(CommitProblem::new).collect())
    }
}

register_plugin!(ConventionalCommitPlugin, commit_checks);

/// The commit the command was started from, or an error when there is none.
fn pending_draft() -> Result<CommitDraft, Error> {
    host::pending_commit()?.ok_or_else(|| Error::Failed("No Git repository for this commit.".into()))
}

fn set_message(draft: &CommitDraft, text: &str) -> Result<(), Error> {
    host::set_commit_message(draft.revision, text).map_err(|error| match error {
        Error::Stale => Error::Failed("The commit changed meanwhile. Run the command again.".into()),
        other => other,
    })
}

fn token_items(tokens: &[Token]) -> Vec<PickItem> {
    tokens
        .iter()
        .map(|token| {
            let item = PickItem::new(&token.name, &token.name);
            if token.description.is_empty() {
                item
            } else {
                item.description(&token.description)
            }
        })
        .collect()
}

fn pick_one(title: &str, items: &[PickItem]) -> Result<String, Error> {
    host::pick(title, items)?.ok_or(Error::Cancelled)
}

fn ask(prompt: &str, value: Option<&str>) -> Result<String, Error> {
    host::input(prompt, value)?.ok_or(Error::Cancelled)
}
