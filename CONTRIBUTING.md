# Contributing

Thanks for helping! Issues and pull requests are welcome.

## Build and test
```sh
git clone https://github.com/itndot/dictator
scripts/fetch-tinyasr.sh && scripts/fetch-sparkle.sh && scripts/fetch-models.sh
(cd core && cargo test --release)
apps/macos/build.sh            # ad-hoc signed build in build/Dictator.app
apps/macos/run-tests.sh        # core tests + Swift platform tests
```
Core regression tests that need models skip themselves when the models are missing.

## Guidelines
- Keep idle cost at zero: no timers or polling while idle, no work in the event-tap callback beyond atomics.
- Never log recognised text, clipboard contents or letter/digit key codes.
- UI strings, colours and sizes live in `design/tokens.json` (run `scripts/gen-tokens.py`; the generated Swift file is committed).
- Core logic that can be a pure function should be one, with a test.
- Commits follow [Conventional Commits](https://www.conventionalcommits.org/): `feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:` … — imperative, lowercase subject, no trailing period.

By contributing you agree that your work is licensed under GPL-3.0-or-later.
