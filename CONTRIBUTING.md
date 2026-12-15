## Contributing guidelines

1. Your PR should pass CI which includes:
  - `cargo test`
  - `cargo build`
  - `cargo fmt`
  - `cargo clippy`
1. Your code must not be AI generated (see below for AI usage guidelines)
1. Work on an issue instead of working on something that hasn't been discussed, unless given the go ahead from me via discord.
1. Use the pull request template. Not using one is an instant closure of your PR.
1. Don't make a massive pull request that has e.g. a 10k diff.
1. Your code will be licensed under the same license as this repository
1. All your code must have documentation. `#![deny(missing_docs)]` has been added to the repo and will be caught by CI/CD

## AI Guidelines:
- No AI generated code is allowed. The goal is to be usable by both sides of the AI spectrum.
- AI should not be shown as a Sub author in your commits. This will be treated as AI generated code. If you know how to code, you can create a PR yourself.

### Acceptable uses of AI:

> These are use cases which I can't verify if you used AI, so I would rather you declare it than hide it from me.

1. Using it to understand the codebase
1. Understanding where a bug lives / why it may be happening
1. Translations for the pull request. Not for adding translations to the crate.
