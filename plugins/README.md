# The quad plugin

`quad` is a [Claude Code plugin](https://code.claude.com/docs/en/plugins-reference) whose skill
teaches an agent to draw a flow diagram by writing a `.quad` file and compiling it.

The marketplace that lists it is `.claude-plugin/marketplace.json` at the repository root, which is
the only place `claude plugin marketplace add` looks: there is no syntax for a marketplace held in
a subdirectory. So the manifest is at the root and the plugin is here.

## Install it

The skill compiles what it writes, so `quadc` has to be there. Homebrew installs it on macOS and
Linux; where a Rust toolchain is already installed, `cargo install --git
https://github.com/thomergil/quad quadc` does the same.

```sh
brew install thomergil/quad/quad
claude plugin marketplace add thomergil/quad
claude plugin install quad@quad
```

The skill is `/quad:draw`. When editing it, `claude plugin marketplace add .` registers the working
tree instead of GitHub.

## What is in it

```
.claude-plugin/marketplace.json          the marketplace, at the repository root
plugins/quad/
├── .claude-plugin/plugin.json           the plugin
└── skills/draw/
    ├── SKILL.md                         the language, and the compile-and-look loop
    └── references/
        ├── statements.md                every statement, and what each one refuses
        ├── recipes.md                   whole files that draw a picture worth having
        ├── diagnostics.md               every diagnostic, and what to do about it
        └── themes.md                    the theme file, every key and its default
```

`SKILL.md` is what loads when the skill triggers, so it carries the language and the loop and
nothing else. The four reference pages load only when the answer is not in it.

## Editing it

Every block fenced ```` ```quad ```` is a whole file that must compile, and every block fenced
```` ```toml ```` is a theme that must read. `crates/quadc/tests/skill.rs` holds them to it, so a
statement that changes meaning fails `cargo test --workspace` rather than teaching an agent to
write a file the compiler refuses.

A fragment that is not a whole file carries no language on its fence. That is the only way to write
one — a fragment fenced as `quad` fails the test.
