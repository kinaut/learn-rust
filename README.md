<div align="center">

# 🦀 Learn Rust by Doing

**An interactive terminal-based (TUI) Rust learning platform — from binary `0`/`1` to a real CLI app, powered by the real `rustc` compiler.**

[![Rust 2024](https://img.shields.io/badge/Rust-2024%20Edition-orange?logo=rust)](https://www.rust-lang.org/)
[![Built with Ratatui](https://img.shields.io/badge/TUI-Ratatui-blue)](https://ratatui.rs/)
[![Lessons](https://img.shields.io/badge/Curriculum-24%20Lessons-brightgreen)](#-24-lesson-curriculum)
[![Languages](https://img.shields.io/badge/Languages-English%20%7C%20T%C3%BCrk%C3%A7e-purple)](#-add-a-new-language)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

**English** | [Türkçe](README.tr.md)

</div>

---

## 🎯 Why This Project?

Most Rust tutorials assume you already know another programming language and bounce you between a browser, an IDE, and a terminal.

**Learn Rust by Doing** runs **100% inside your terminal**:
- Starts from absolute zero — electricity (`1`/`0`), CPU, RAM, and terminal commands — and builds all the way up to **Ownership, Borrowing, Traits, Lifetimes, Iterators, Tests, and a Capstone Project**.
- Compiles and runs every line you write using the **real `rustc` compiler** on your machine, in an isolated sandbox with timeout & deadlock protection.
- Features a **first-run Language Picker (`English` / `Türkçe`)** — no extra setup or external files required; everything is embedded in a single binary.

```text
┌─ 🦀 Learn Rust  |  Lesson 07: Ownership & Move  |  Step 3/6 ───────── [/] Search ─┐
│                                                                                   │
│  Compile & Run your code inside the terminal:                                     │
│    1 │ fn main() {                                                                │
│    2 │     let s1 = String::from("hello");                                        │
│    3 │     let s2 = s1;                                                           │
│  > 4 │     println!("{s1}");                                                      │
│    5 │ }                                                                          │
│                                                                                   │
├── Real rustc Output ──────────────────────┬── 💡 Why did this happen? ────────────┤
│ error[E0382]: borrow of moved value: `s1` │ `s1` owned heap data and moved it to  │
│  --> main.rs:4:15                         │ `s2`. After a move, the old variable  │
│   |  value used here after move           │ is no longer valid.                   │
│                                           │                                       │
│                                           │ Press [Tab] to reveal fix strategies  │
└─ [Enter] Run · [Tab] Solutions · [Ctrl+R] Reset · [Ctrl+L] Lessons · [Ctrl+Q] ────┘
```

---

## ✨ Key Features

1. **Zero-to-Hero 24-Lesson Curriculum (`00` – `23`):**
   - Grounded in *The Rust Programming Language* book, covering hardware basics, CLI flags, `fn main`, variables (`let`, `mut`, `const`, shadowing), data types, functions, control flow, **Ownership**, **Borrowing & References**, `struct` & `impl`, `enum` / `Option` & `match`, `Vec` & `HashMap`, `Result` & `?`, Generics / `trait` / Lifetimes (`'a`), closures, iterators, automated tests, and modules.
   - Includes **5 review checkpoints**, a **Sequential Bug Hunt (`🕵️`)**, a **Fill-in-the-Blank Workshop (`✏️`)**, and a **Capstone Order Engine (`🏆`)** that accepts 15+ valid coding styles.
2. **"Why First, How Second" 2-Stage Error Guide:**
   - Shows the **real `rustc` compiler diagnostic** on the left and explains **why** the error occurred on the right.
   - Fix strategies stay hidden until you press **`[Tab]`** (or **`[F2]`**), encouraging real understanding instead of copy-pasting.
3. **Smart Output Verification:**
   - Accepts minor text/case/punctuation variations on print exercises with a friendly *"Different wording, but the logic is right!"* message, while enforcing strict numeric accuracy for integers, floats (`12.5`), and signed values (`-5`).
4. **Non-Disruptive Top-Right Search (`/` or `Ctrl+F`):**
   - Forgot a concept, flag, or error code? Search it anytime — a concise **`↺ Quick Review`** card is dynamically inserted right between your current step and the next step!
5. **Built-in Bilingual Support (English & Turkish):**
   - Opens with an interactive **Language Picker** on first launch and remembers your choice. Switch anytime with `--lang en` or `--lang tr`.

---

## 🚀 Quick Start

### Prerequisite: Rust Compiler (`rustc`)
Because your code is compiled with the real Rust compiler, install Rust once if you don't have it yet:
- **Windows:** Download and run [`rustup-init.exe`](https://rustup.rs) (accept the Microsoft C++ Build Tools prompt if shown).
- **macOS / Linux:**
  ```sh
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  ```

### Option 1: Build & Run from Source (Windows / macOS / Linux)
```sh
git clone https://github.com/kinaut/learn-rust.git
cd learn-rust
cargo run --release
```
*(Convenience scripts are also included: `.\calistir.bat` on Windows, `./calistir.sh` on Linux/macOS.)*

### Option 2: Pre-built Windows Binary
Download the latest `.zip` from the [**Releases**](https://github.com/kinaut/learn-rust/releases) page, extract it, and double-click `rust-ogrenme.exe`.

---

## 🛠️ CLI Options

```text
--lang <code>        Start directly in a specific language (e.g., --lang en, --lang tr)
--lesson <n>         Jump directly to lesson <n> (0..23)
--reset              Reset saved progress and language preference
--content <dir>      Load a live `locales/` directory from disk (great for translators!)
--list-langs         List embedded languages
-h, --help           Show help
-V, --version        Show version
```

---

## 📚 24-Lesson Curriculum

<details>
<summary><b>Click to expand all 24 lessons (00 – 23)</b></summary>

| # | Topic | # | Topic |
| :-: | :--- | :-: | :--- |
| **00** | How a Computer Works (`0` & `1`, CPU, RAM) | **12** | Structs & `impl` Methods |
| **01** | Terminal, Commands & Flags | **13** | Enums, `Option` & `match` |
| **02** | Program Anatomy (`fn main` & `println!`) | **14** | 🧩 Checkpoint 3: Modeling Data |
| **03** | Variables (`let`, `mut`, `const`, Shadowing) | **15** | Collections (`Vec`, `String`, `HashMap`) |
| **04** | 🧩 Checkpoint 1: Basics in Action | **16** | Error Handling (`Result`, `panic!`, `?`) |
| **05** | Data Types & Compound Types | **17** | Generics, Traits & Lifetimes (`'a`) |
| **06** | Functions & Control Flow (`if`, `loop`, `for`) | **18** | Closures, Iterators & Automated Tests |
| **07** | Ownership & Move Semantics | **19** | Modules, Crates & Visibility |
| **08** | 🧩 Checkpoint 2: Flow & Memory | **20** | 🧩 Checkpoint 4: Real-World Patterns |
| **09** | Borrowing & References (`&T`, `&mut T`) | **21** | 🕵️ Sequential Bug Hunt (5 Compiler Errors) |
| **10** | Slices (`&str`, `&[T]`) | **22** | ✏️ Fill-in-the-Blank Workshop |
| **11** | String vs `&str` Deep Dive | **23** | 🏆 Capstone Project: Order Engine |

</details>

---

## ⌨️ Keyboard Shortcuts

| Mode | Keys |
| :--- | :--- |
| **Lesson / Quick Review** | `[Enter]` continue · `[←]` back · `[↑↓]` scroll · `[Ctrl+L]` lesson picker · `[/]` search · `[q]` quit |
| **Multiple Choice** | `[↑↓]` or `[1-9]` select · `[Enter]` submit / continue · `[←]` back · `[Ctrl+L]` lessons · `[/]` search · `[q]` quit |
| **Code & CLI Editor** | `[Enter]` compile & run · **`[Tab / F2]` toggle solutions** · `[↑↓]` select editable line · `[Alt+↑↓]` scroll code · `[Home]` smart home · `[Ctrl+←/→]` jump word · `[Ctrl+U]` clear line · `[Ctrl+R]` reset step · `[Ctrl+S]` save `.rs` · `[Ctrl+L]` lessons · `[Ctrl+B / Alt+←]` back · `[Ctrl+F]` search · `[Ctrl+Q]` quit |
| **Top-Right Search** | Start typing · `[↑↓]` pick result · `[Enter]` insert Quick Review · `[Esc]` close |

---

## 🌍 Add a New Language (Contributions Welcome!)

Want to bring **Learn Rust by Doing** to Spanish, German, French, Japanese, Portuguese, or another language?
All text is cleanly separated into TOML files under `locales/<lang>/`:

1. Copy `locales/en/` to `locales/<your-code>/` (e.g. `locales/es/`).
2. Translate `ui.toml`, `hatalar.toml`, `sozluk.toml`, and `dersler/*.toml`.
3. Preview live without recompiling: `cargo run -- --content locales --lang <your-code>`.
4. Run `cargo test` and open a Pull Request!

See [CONTRIBUTING.md](CONTRIBUTING.md) for details.

---

## 🧪 Running Tests

```sh
cargo clippy --all-targets -- -D warnings
cargo test
```

## 📄 License

Open source under the [MIT License](LICENSE).

---

<div align="center">
If you find this project helpful, consider giving it a ⭐ on GitHub!
</div>
