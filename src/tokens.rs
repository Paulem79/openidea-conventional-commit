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
            footer_types: footer_section(root)?,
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

/// Footer types come either as an object keyed by name (the built-in form) or
/// as an array of `{ "name", "description" }` objects, as the bundled schema allows.
fn footer_section(root: &Map<String, Value>) -> Result<Vec<Token>, String> {
    let Some(Value::Array(items)) = root.get("footerTypes") else {
        return section(root, "footerTypes");
    };
    items
        .iter()
        .map(|item| -> Result<Token, String> {
            let item = item
                .as_object()
                .ok_or("each \"footerTypes\" entry must be an object")?;
            let name = item
                .get("name")
                .and_then(Value::as_str)
                .ok_or("each \"footerTypes\" entry needs a \"name\"")?;
            let description = item
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .replace("<br>", " ");
            Ok(Token {
                name: name.to_string(),
                description,
                scopes: Vec::new(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUNDLED_SCHEMA: &str = include_str!("../defaults/conventionalcommit.schema.json");

    #[test]
    fn array_form_footers_keep_the_configured_types() {
        let json = r#"{"types":{"feat":{}},"footerTypes":[{"name":"Refs","description":"Issue reference"}]}"#;
        let tokens = Tokens::parse(json).unwrap();
        assert_eq!(tokens.types.len(), 1);
        assert_eq!(tokens.types[0].name, "feat");
        assert_eq!(tokens.footer_types.len(), 1);
        assert_eq!(tokens.footer_types[0].name, "Refs");
        assert_eq!(tokens.footer_types[0].description, "Issue reference");
    }

    #[test]
    fn array_form_matches_the_bundled_schema() {
        // The schema must still declare the array form this parser accepts.
        let schema: Value = serde_json::from_str(BUNDLED_SCHEMA).unwrap();
        let variants = schema["properties"]["footerTypes"]["anyOf"].as_array().unwrap();
        let array = variants
            .iter()
            .find(|v| v["type"] == "array")
            .expect("schema declares the array form");
        let item = &array["items"];
        assert!(item["required"].as_array().unwrap().contains(&Value::from("name")));
        assert!(item["properties"]["description"]["type"] == "string");

        let json = r#"{"types":{"fix":{}},"footerTypes":[{"name":"Closes"},{"name":"Refs","description":"Ref"}]}"#;
        let tokens = Tokens::parse(json).unwrap();
        let names: Vec<&str> = tokens.footer_types.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Closes", "Refs"]);
    }

    #[test]
    fn array_footers_need_a_name() {
        assert!(Tokens::parse(r#"{"footerTypes":[{"description":"x"}]}"#).is_err());
        assert!(Tokens::parse(r#"{"footerTypes":["Refs"]}"#).is_err());
    }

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
