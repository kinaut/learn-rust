# Contributing to Learn Rust by Doing 🦀

Thank you for your interest in contributing! Whether you want to fix a typo, improve a lesson, report a bug, or translate the platform into a new language, your help is welcome.

---

## 🌍 Adding a New Language Pack (Easiest High-Impact Contribution!)

All UI text, error explanations, glossary entries, and lessons live in TOML files under `locales/<lang>/`:

1. Copy `locales/en/` to `locales/<code/>` (use a lowercase ISO 639-1 code such as `es`, `de`, `fr`, `pt`, `ja`).
2. Translate:
   - `ui.toml` (65 UI strings — keep all `{...}` placeholders intact)
   - `hatalar.toml` (compiler error explanations & fix strategies)
   - `sozluk.toml` (glossary & quick-review cards)
   - `dersler/00_*.toml` through `23_*.toml` (24 lessons — keep Rust code keywords/identifiers valid!)
3. Test live without rebuilding:
   ```sh
   cargo run -- --content locales --lang <code>
   ```
4. Add your language's native display name to `dil_gorunen_adi()` in `src/main.rs`.
5. Run the full verification suite:
   ```sh
   cargo fmt --all -- --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```
6. Open a Pull Request!

---

## 🛠️ Code & Curriculum Contributions

1. Fork the repository and create a branch from `main`.
2. Make focused, clean changes.
3. Ensure formatting, lints, and all unit/integration tests pass:
   ```sh
   cargo fmt --all
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```
4. Submit a Pull Request describing *what* changed and *why*.

---

## 🐛 Reporting Bugs

Please open an [Issue](https://github.com/kinaut/learn-rust/issues/new/choose) and include:
- Your OS & terminal (e.g., Windows Terminal, macOS Terminal, Ubuntu GNOME Terminal)
- Output of `rustc --version`
- Lesson & step number where the issue occurred
- Steps to reproduce
