# Changelog

What changes for you in each release of uals. To update, see [Update](https://github.com/zhimbura/ultimate-ai-local-search#update).

## 0.1.6 - 2026-12-30

- **`install.sh` repairs a broken Semble by itself.** Run it again and it replaces a Semble whose dependencies differ from the tested ones. You no longer need to delete anything by hand.
- A search by meaning no longer reports `ast-index failed (... output is not JSON ...)` when no symbol matches. Nothing was broken: there was just nothing to show.
- The installer tells you to run `uals refresh` once. Without it there is no search by symbol.
- The README has a quick start, an update guide and a table of common problems.

## 0.1.5 - 2026-12-30

**Update if you installed uals for the first time after 15 December 2026:** search by meaning did not work for you. `uals doctor` shows it as `✗ semble: ... 'tokenizers.Tokenizer' object has no attribute 'get_vocab'`. To fix it, run `git pull` and `./install.sh` in the uals checkout.

**Fixed**

- **Semantic search after a fresh install.** A new version of a Semble dependency broke it. The installer now takes the dependency versions uals was tested with.
- **`usages` lost calls in Kotlin projects.** For a symbol with its class, such as `Store.load`, the answer said `complete` but left out calls from tests, from build types and flavors that kotlin-lsp does not load (`src/release`), and from Android code that uses shared multiplatform code. These calls are now listed. They have no `[n]` mark, because they are found by name only.
- **`usages` listed generated code.** Files that `.gitignore` excludes, such as `build/generated`, are left out.
- Updated two libraries with known vulnerabilities (`url`, `serde_json`).

**Good to know:** for a common name, such as `start`, the answer can now include calls of other functions with the same name from tests. Lines with `[n]` are the exact ones.

## 0.1.4 - 2026-11-16

- When you search for a name that does not exist, the answer now says so. Before, it showed only code with a similar meaning, which looked like a real match.

## 0.1.3 - 2026-11-13

- Exact `usages` now work in many Android projects that kotlin-lsp could not open before.
- jdtls no longer writes Eclipse files (`.project`, `.classpath`, `.settings`) into your project.

## 0.1.2 - 2026-11-13

- **Changed:** kotlin-lsp and jdtls are off by default, because loading a large Gradle project takes minutes and gigabytes of memory. To turn them on, see [Precise usages](https://github.com/zhimbura/ultimate-ai-local-search#precise-usages).
- A language server that could not load your project no longer makes `usages` answer "0 usages".
- The uals skill loads again: its description broke the file format.

## 0.1.1 - 2026-11-13

- **New: exact `usages`.** uals asks the language servers you have installed, so it tells apart two functions with the same name, the way an IDE does.
- The installer picks a Python version that Semble supports, so you do not need a C compiler.

## 0.1.0 - 2026-11-12

- First release: one search by symbol, text and meaning over every repository in a folder, as an MCP server and a command line tool.
