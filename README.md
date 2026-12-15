# Conventional Commit for OpenIDEA (`paulem.conventional-commit`)

OpenIDEA port of [idea-conventional-commit](https://github.com/lppedd/idea-conventional-commit) by Edoardo Luppi (MIT), the IntelliJ plugin for [Conventional Commits](https://www.conventionalcommits.org/).

The IntelliJ version completes the commit message as you type. OpenIDEA's plugin API does not offer completion inside the commit message box, so this port works through the commit tool's own hooks: a message toolbar button, a before-commit check, and commands.

## Status: incomplete

This port is **incomplete**. The main feature of the IntelliJ plugin, completion as you type in the commit message, is missing: OpenIDEA's plugin API has no completion provider for the commit message box.

Completion there would be a strong future addition, for this plugin and for OpenIDEA in general. It needs a commit-message completion provider in the plugin API. The rest of the workflow (format check, guided builder, fix command, custom tokens) is in place below.

## Features

- **Before-commit format check** (`Conventional Commit: message format`, listed in *Commit Options*): flags a message that does not follow Conventional Commits 1.0.0:
  - header not in the form `type(scope): description`, with or without a scope and `!`;
  - missing space after the colon, or extra spaces after it;
  - empty description, empty scope `()`, spaces in the scope;
  - spaces around the type (for example `feat (ui):`);
  - no blank line between the header and the body.
- **Compose Message…** (commit message toolbar, and *Tools* menu): a guided builder that writes the message for you:
  1. commit type (with the description from the tokens as a hint);
  2. scope, from the scopes the type defines, or a free value;
  3. breaking change (adds `!`);
  4. subject, pre-filled from the current header;
  5. body (optional);
  6. footer (optional): token and value, such as `Refs`, `Closes` or `Co-authored-by`.
  The result replaces the commit message. The builder runs only while the message is still the one it read, so typing in the meantime cannot be overwritten.
- **Fix Message Format** (commit message toolbar, and *Tools* menu): normalises the header (spacing, empty or spaced scope, scope whitespace joined with `-`, `!`), and puts a blank line before the body. The body and footers are kept as they are.
- **Custom tokens**: a `conventionalcommit.json` file at the project root replaces the built-in types, scopes and footers. The format is the one of the upstream plugin (see `defaults/conventionalcommit.schema.json`). The upstream defaults are in `defaults/conventionalcommit.json`; copy them as a starting point. An invalid file shows a warning and the built-in tokens are used.

### Example `conventionalcommit.json`

```json
{
  "types": {
    "feat": { "description": "Changes that introduce a new feature." },
    "build": {
      "description": "Changes to the build system.",
      "scopes": { "gradle": {}, "npm": {} }
    }
  },
  "footerTypes": {
    "Refs": { "description": "The commit references another commit by its hash ID." }
  }
}
```

## What is not ported

| IntelliJ feature | Status in OpenIDEA |
| --- | --- |
| Completion as you type in the commit message | Not available: the plugin API has no completion provider for the commit message box. Use *Compose Message…* instead. |
| Template completion with live ranges (`SHIFT+TAB` between tokens) | Replaced by the step-by-step *Compose Message…* builder. |
| Quick Documentation for tokens | Token descriptions are shown as hints in the builder's pickers. |
| Inspection highlights in the editor and the `Ctrl+Alt+L` reformat | Replaced by the before-commit check and the *Fix Message Format* command. |
| Toggling each inspection in settings | Use *Commit Options* to turn the check off for a commit. |
| Extension API (`CommitTypeProvider`, `CommitScopeProvider`, …) | Not ported: OpenIDEA plugins register their own commands and checks, not providers for this message. |
| Spell checking, syntax highlighting and colour schemes of the message editor | Not ported. |
| Custom tokens path in settings, *Export built-in defaults*, co-authors list | Not ported. Only `conventionalcommit.json` at the project root is read. |
| `Ctrl+Alt+L` shortcut to reformat | Not ported. Both commands are in the *Tools* menu and the commit toolbar. |

## Build & Test

```sh
cargo test                       # unit tests for the message rules and the token file
openidea-plugin build            # compile dist/plugin.wasm and validate the package
openidea-plugin pack             # write paulem.conventional-commit-1.0.0.oiplugin
openidea-plugin link             # load this folder in OpenIDEA (Settings › Plugins)
```

## Capabilities & Permissions

- **Required**:
  - `project.read` (*Low risk*): reads `conventionalcommit.json` at the project root, if it exists.
  - `vcs.read` (*Low risk*): reads the commit being prepared, for the before-commit check and the builder's pre-filled values.
  - `vcs.write` (*Medium risk*): replaces the commit message, only when you run *Compose Message…* or *Fix Message Format*.

The plugin starts no process and makes no network request.

## Attribution

- Original plugin: [lppedd/idea-conventional-commit](https://github.com/lppedd/idea-conventional-commit), MIT License, Copyright (c) 2019 Edoardo Luppi.
- Built-in tokens (`defaults/`) come from that project, under the same licence.
- The compiled plugin includes the OpenIDEA plugin SDK (`openidea-plugin`, Apache License 2.0). Its full licence and attribution notices are in [LICENSE](LICENSE) and [NOTICE](NOTICE).
- This port is MIT licensed, see [LICENSE](LICENSE).
