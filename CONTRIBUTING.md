# Contributing to Coolapk CLI

Improve the Rust command-line interface, structured output, offline helpers and explicit authentication boundaries. Keep platform compatibility claims and real user-authorized side effects distinct.

## Local verification

Use the Rust toolchain in rust-toolchain.toml. From the repository root:

```sh
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

Tests cover command parsing, JSON errors, encoding, credential file permissions and protocol fixtures. Test new logic with synthetic inputs and fake endpoints. Actual login, posting, upload or messaging is a separate live verification step, only when separately authorized; do not treat captured login data or platform rejection as a test bypass.

## Review evidence

Include version/commit, platform, minimal command and redacted error/result sample. Preserve source distinctions (partial fragments are not full posts), structured errors, credential boundaries, explicit authorization and timeout reconciliation. Never commit real cookies/tokens, APK extractions, private messages, personal writing-style archives or user screenshots. Report exact offline versus actual platform checks; do not overstate compatibility with changing nonofficial APIs. Preserve THIRD_PARTY_NOTICES.md and the licensing boundary for protocol references.


## Contribution workflow

Search existing issues and PRs, then create one focused branch from the default branch. Use the account's shared issue/PR templates or any repository-specific template. Explain the problem, actual tests and remaining limitations; keep unrelated changes out. Sensitive security reports belong in a private vulnerability channel if enabled or a private maintainer contact.

Contributions must be yours to submit and compatible with the existing MIT repository license. Preserve applicable notices. Human and AI-assisted contributions use the same evidence and review standard.
