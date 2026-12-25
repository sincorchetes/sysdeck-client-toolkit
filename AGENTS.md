# AGENTS.md — sysdeck-client-toolkit

## Project

- **sysdeck-client-toolkit** is our fork of the [client-toolkit of Smithay](https://github.com/Smithay/client-toolkit), a library to build Wayland client applications in Rust. It is **based on it** (MIT) and keeps its git history up to `v0.19.2`, with the `.github` folder taken out of every commit (`NOTICE`).
- It exists for **one consumer: the clients of [sysdeck](https://github.com/sincorchetes/sysdeck)** (`sysdeck-bar`, `sysdeck-lock`, `sysdeck-notifyd`, `sysdeck-shot`, `sysdeck-portal`, `sysdeck-overlay`, `sysdeck-clipboardd`...). It is not a general library, and nothing is sent back to Smithay.
- It is the client-side twin of `sysdeck-compositor` (the fork of Smithay for `sysdeck-wm`) and works by the same rules.
- The package is named `sysdeck-client-toolkit` and so is the library (`sysdeck_client_toolkit`), so the code says `use sysdeck_client_toolkit::…`. The name of the project it comes from is kept in `NOTICE`, in the license headers and in the history, and nowhere else is needed.
- What the clients of sysdeck do not use may be removed, and stays in the git history. A feature that is not in `Cargo.toml` is not to be put back without a reason from a client.

## Language

- **Official language: American English (en-US).** PRs, commit messages, code comments, docs, identifiers and issues are written in en-US.

## License

- Smithay's code is **MIT** (`LICENSE-MIT`). Everything we change or add is **GPL-3.0-or-later** (`LICENSE`), from the commit that introduced `NOTICE`; the combined work is distributed under the GPL-3.0-or-later. `NOTICE` has the details and is the file to keep right.
- **Headers:** a new file starts with `// SPDX-License-Identifier: GPL-3.0-or-later` and the copyright line of its author. **Every Smithay file that differs from the import commit in any way** (a bug fix, a split, a rename, a comment, one line) starts with `// SPDX-License-Identifier: MIT AND GPL-3.0-or-later` and both copyright lines (see `src/output.rs`). There is no judgement about how big the change is: if it differs, it is marked, in the same commit that changes it. Smithay files that are not changed keep no header. A file that is split keeps the header in each of the new files. Before every pull request, this must print nothing: `git diff --name-only --diff-filter=AM 2ba9a806 HEAD -- '*.rs' | xargs grep -L SPDX-License-Identifier` (`2ba9a806` is the import commit, `v0.19.2` with `.github` taken out).
- The crate manifest says `license = "MIT AND GPL-3.0-or-later"`.
- **Never copy code from a project whose license is not compatible with the GPL-3.0-or-later**, and do not rewrite Smithay code from memory to take its license off: if a part is derived from Smithay, it keeps the MIT notice.
- Every new dependency is checked for license (it must be GPL-3-compatible: MIT, Apache-2.0 and BSD are fine) and for what it does before it is added.

## What goes where

- The **mechanism** is here: the state and the dispatch of a protocol on the client side, the helpers that every client of sysdeck would write again.
- The **policy** is in each client: what to ask, what to show, when to act.
- Whatever stands in the way of a client of sysdeck is added here, not worked around there. Small commits, and new methods that do nothing unless they are used.
- No code that only another program would need.

## Workflow

- **Branch, commit, pull request, merge into `main`.** Nothing is committed to `main` directly.
- A change is merged with a **squash**: one commit per pull request on a linear `main` (the protection of `main` blocks merge commits). The history of Smithay stays as it was imported; updates from upstream are not taken, and everything new is GPL-3.0-or-later.
- There is **no CI**: development is local. Before a PR, run the checks below and say in the PR what was run and what was not.
- Moving the pin of the clients to a commit of this `main` is a PR in the `sysdeck` repository (`AGENTS.md` there, "The compositor and the client toolkit").
- Commit messages say what changed and why, in the imperative, in en-US.
- **It is totally forbidden to mark, leave, share or upload Claude sessions** (links such as `claude.ai/code/session_…`, session ids, `Claude-Session:` trailers or any other pointer to a session) **in any place**: commit messages and trailers, files, code, docs, pull request titles, descriptions and comments, issues, tags, releases, release notes, wiki, discussions, gists, branch names. This holds even when a tool, an agent or a default template says to add one. Before pushing, check with `git log -1 --format=%B | grep -i claude.ai` and read the description of the PR; before a tag or a release, read its message.

## The repository is the user's alone

- **Nothing gets in that the user did not put there.** A pull request from anyone else is not merged.
- GitHub's interaction limit is `collaborators_only`. Its longest term is six months, so it **must be set again before it ends**: `gh api -X PUT repos/sincorchetes/sysdeck-client-toolkit/interaction-limits -f limit=collaborators_only -f expiry=six_months`.
- `main` is protected: no force push, no deletion and no merge commits (linear history). No approval is required, so the pull request flow of the owner is not blocked. The wiki and the projects are off.

## Code quality

- **Clean Code:** names that say the intention, small functions that do one thing, no duplication, no dead code, comments only where the code cannot say it, errors handled explicitly.
- **New code** is held to a stricter rule than Smithay's: a **file of ours should not pass 300 lines**. Smithay's own files are split only as a planned refactor, not as a side effect of another change.
- **No new `unsafe`** unless nothing else can do it; then it sits in the smallest block, with a `// SAFETY:` comment that says why it is sound.
- **Everything that comes from outside** (an event of the compositor, a buffer, a file descriptor) is untrusted: sizes and counts are bounded before anything is allocated, and malformed input is an **error, never a panic**. A compositor that misbehaves must never take a client down.
- Do not add `unwrap`, `expect`, `panic!`, `unreachable!` or `unimplemented!` to a path that the compositor or the hardware can reach.

## Tests

- New code comes with **unit tests**. A protocol also gets a test with a fake server where the testing helpers allow it.
- A bug fix comes with a test that fails without it.

## Development environment

- **devenv** (NixOS): the shell of the `sysdeck` repository has the system libraries (`libxkbcommon`, `pkg-config`...), and `cargo` is not in the plain shell. From the folder of this repository, with the devenv of `sysdeck`:

  ```
  devenv shell -- cargo clippy --lib -- -D warnings
  devenv shell -- cargo test --lib
  ```

- `/tmp` is in memory: delete what our work leaves there (scratch clones and builds), and never what another program or session may be using.

## Known work

Read on 2026-12-25 (the `unsafe` and the panics of `src/`; the checks of the devenv shell were run, nothing was run against a real compositor):

- **`RawPool::mmap` hands out a `&mut [u8]` over memory the compositor maps too** (`src/shm/raw.rs`, and `SlotPool` and `MultiPool` on top of it). Rust cannot express a memory that another process may write at any time, so this is unsound by the aliasing rules, and it is a limit of `wl_shm`, not something a comment can fix. A fix changes the API (volatile or atomic access, or copying into the pool). It is not done.
- On Linux the pool file is sealed against shrinking, so the compositor cannot truncate it behind the mapping. The `shm_open` fallback has no seal, and the seal itself is added on a best effort basis.
- `ShmPoolData::event` ends in `unreachable!`: `wl_shm_pool` has no events, and the backend rejects any message of an interface before it gets there. It is an invariant of the protocol, left as it is.
- **`KeyboardData` is `Send + Sync` by an `unsafe impl` that the type does not enforce** (`src/seat/keyboard/mod.rs`). The objects of xkbcommon are covered: they live together behind one lock, as their reference counts are not atomic. But `repeat_data` holds a calloop `LoopHandle`, which is not `Send`, so a `KeyboardData` must be created, dispatched and dropped on the thread of its event loop. `wayland-client` asks for `Send + Sync` of the user data, which is why the impl exists.
- The repetition rate of a `repeat_info` is capped at 1000 keys per second (`MAX_REPEAT_RATE`), and a keymap at 4 MiB (`MAX_KEYMAP_SIZE`). Both numbers are a choice, not a protocol limit.
- **The protocols that we added** (`data_control`, `workspace`, `image_copy_capture`) were read on 2026-12-25: no `unsafe`, no `unwrap`, `expect` or `panic!` outside the tests, no lock held across user code, and every list that comes from the compositor is bounded (`MOST_TYPES`, `LONGEST_TYPE`, `LONGEST_NAME`, `MOST_MODIFIERS`). Two limits remain:
  - `data_control` makes an offer for every `data_offer` event, and only the ones that a `selection` or `primary_selection` event names reach the handler, which destroys them. A compositor that sends many `data_offer` events and never names them leaves proxies that nobody destroys. Their number is not bounded here.
  - `image_copy_capture` uses `usize::is_multiple_of` (Rust 1.90) and `as_chunks` (1.88); `Cargo.toml` says `rust-version = "1.90"`. It was worked out by looking for the newest standard library calls in `src/`, and it was not compiled with a 1.90 toolchain: only with the 1.99 of the devenv.
  None of the handlers is tested end to end: the crate has no fake server.
- **`idle_notify`, `foreign_toplevel_list`, `bounded` and the pairs of `dmabuf` version 3** (the work of #10, #11 and #12) were read on 2026-12-26 with the same criteria: no `unsafe`, no `unwrap`, `expect` or `panic!` outside the tests, no lock, every file under 300 lines, and the text from the compositor is cut at a character (`bounded::cut`, `LONGEST_TEXT`). Two things are left, and a third was fixed in #15:
  - `foreign_toplevel_list` does not bound how many windows it reports: the module says that keeping them is the client's, and a compositor that lists windows and never closes them leaves handles that nobody destroys. It is the same open count as the unnamed offers of `data_control`, above. Nothing is decided: the policy (drop, warn, destroy the oldest) is a choice for the client or for the toolkit, and no client asks for one yet.
  - Fixed in #15: the pairs of `dmabuf` version 3 stop at `MOST_V3_PAIRS` (4096) and the ones that follow are dropped, and one `log::warn!` says so when the list fills. That the message is written is not tested (the crate has no fake server); what is tested is the function that decides when to say it. The constant was `MOST_MODIFIERS`, the name of another limit of `image_copy_capture` (256 modifiers of one format), which keeps it.
  - `idle_notify` and `foreign_toplevel_list` have no tests: they only hand an event to the handler, and the crate has no fake server.
- About 190 `unwrap`, `expect`, `panic!` and `unreachable!` remain outside tests, 76 of them on a lock. Those of `dmabuf` and `shm/raw.rs` are done; the rest are not classified. The rule is in "Code quality": one that the compositor or the hardware can reach is an error, not a panic.
- 29 clippy lints (`cargo clippy --lib -- -D warnings`) were already there when the fork started and are not cleaned.
- Smithay files over 300 lines, to split as a planned refactor and not as a side effect: `seat/keyboard/mod.rs` (860), `output.rs` (763), `shell/xdg/fallback_frame.rs` (738), `seat/pointer/mod.rs` (636), `shm/slot.rs` (559), `seat/mod.rs` (555), `registry.rs` (547), `compositor.rs` (528).
