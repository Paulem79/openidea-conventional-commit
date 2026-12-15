//! Commit types, scopes and footer tokens, in the format of the upstream
//! plugin's `conventionalcommit.json`: the built-in defaults, or the project's own file.

use serde_json::{Map, Value};

/// The built-in tokens, copied from idea-conventional-commit (MIT).
const BUILTIN: &str = include_str!("../defaults/conventionalcommit.json");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub name: String,
    pub description: String,
    /// Suggested scopes, in file order. Only commit types define them.
    pub scopes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tokens {
    pub types: Vec<Token>,
    pub footer_types: Vec<Token>,
}

impl Tokens {
    /// The built-in tokens.
    pub fn builtin() -> Self {
        Self::parse(BUILTIN).expect("the built-in tokens are valid")
    }

    /// Parses a `conventionalcommit.json` document. The file replaces the
    /// built-in tokens as a whole; keys it does not know are ignored.
    pub fn parse(json: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(json).map_err(|e| format!("invalid JSON: {e}"))?;
        let root = value.as_object().ok_or("the root must be a JSON object")?;
        if !root.contains_key("types") && !root.contains_key("footerTypes") {
            return Err("expected a \"types\" and/or \"footerTypes\" object".to_string());
        }
        Ok(Self {
            types: section(root, "types")?,
            footer_types: section(root, "footerTypes")?,
        })
    }

    pub fn find_type(&self, name: &str) -> Option<&Token> {
        self.types.iter().find(|token| token.name == name)
    }
}

fn section(root: &Map<String, Value>, key: &str) -> Result<Vec<Token>, String> {
    let Some(value) = root.get(key) else {
        return Ok(Vec::new());
    };
    let entries = value.as_object().ok_or_else(|| format!("\"{key}\" must be an object"))?;
    entries
        .iter()
        .map(|(name, definition)| -> Result<Token, String> {
            let definition = definition
                .as_object()
                .ok_or_else(|| format!("\"{key}.{name}\" must be an object"))?;
            let description = definition
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .replace("<br>", " ");
            let scopes: Vec<String> = definition
                .get("scopes")
                .and_then(Value::as_object)
                .map(|scopes| scopes.keys().cloned().collect())
                .unwrap_or_default();
            Ok(Token {
                name: name.clone(),
                description,
                scopes,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_tokens_keep_the_file_order_and_scopes() {
        let tokens = Tokens::builtin();
        assert_eq!(tokens.types.first().map(|t| t.name.as_str()), Some("refactor"));
        assert_eq!(tokens.find_type("build").unwrap().scopes, ["npm", "gradle", "maven"]);
        assert!(tokens.find_type("feat").is_some());
        assert!(tokens.footer_types.iter().any(|t| t.name == "BREAKING-CHANGE"));
        assert!(tokens.types.iter().all(|t| !t.description.contains("<br>")));
    }

    #[test]
    fn a_custom_file_replaces_the_builtin_tokens() {
        let tokens = Tokens::parse(r#"{"types": {"deps": {"description": "Dependency updates"}}}"#).unwrap();
        assert_eq!(tokens.types.len(), 1);
        assert_eq!(tokens.types[0].name, "deps");
        assert!(tokens.footer_types.is_empty());
    }

    #[test]
    fn invalid_files_are_errors() {
        assert!(Tokens::parse("{").is_err());
        assert!(Tokens::parse("[]").is_err());
        assert!(Tokens::parse("{}").is_err());
        assert!(Tokens::parse(r#"{"types": []}"#).is_err());
        assert!(Tokens::parse(r#"{"types": {"fix": "oops"}}"#).is_err());
    }
}
