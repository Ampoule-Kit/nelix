# Nelix roadmap

What has been built in Nelix, one milestone at a time. Everything up to M10 is done and
part of `27.01`, the first official release. The [changelog](CHANGELOG.md) has the
details of each release.

To plan a milestone, add its features at the end of the table with ⬜. Change that to ✅
when the feature is merged.

| Milestone | Feature | Done |
| --- | --- | :---: |
| **M1: Stabilize and modernize** | Current Rust, dependencies and grammars | ✅ |
| | Tests, benchmarks and security checks in CI | ✅ |
| | Fixes for crashes, lost changes and freezes | ✅ |
| | Fast startup and typing, also in large files and very long lines | ✅ |
| | Code split into focused modules | ✅ |
| **M2: Code folding** | Folding by syntax, or by indentation in other languages | ✅ |
| | Keys and gutter marks to open and close folds | ✅ |
| | Folds that stay in place through edits, undo and reload | ✅ |
| **M3: Automatic file reload** | Open files follow changes by other programs | ✅ |
| | Unsaved changes are never overwritten, and conflicts offer a choice | ✅ |
| | Language servers and git markers follow outside changes | ✅ |
| **M4: File tree** | Sidebar on the left, on the right or floating, with git status and icons | ✅ |
| | Create, rename, move, copy and delete files, with a trash | ✅ |
| | Filter, keyboard and mouse support | ✅ |
| | Floating window for commands, searches and names | ✅ |
| **M5: Settings and language tools** | Settings menu with search, help and live preview | ✅ |
| | Theme browser and key binding editor | ✅ |
| | One-step setup of 15 languages, with their server, formatter and linter | ✅ |
| | Update, roll back and remove installed tools | ✅ |
| | Broken config files still load, and offer a fix | ✅ |
| **M6: Release pipelines** | One tag builds, tests and publishes every platform | ✅ |
| | Every package is installed and started before it is published | ✅ |
| | Checksums and signed build records for every download | ✅ |
| | Weekly dry run | ✅ |
| **M7: Documentation site** | New site with its own design, for computers and phones | ✅ |
| | Guides for the first hour, and for people who come from Vim or Helix | ✅ |
| | Reference pages generated from the code | ✅ |
| | Docs of the latest release and of the development version | ✅ |
| **M8: General cleanup** | Remaining grammars updated | ✅ |
| **M9: Git review and polish** | Undo, stage and unstage changes | ✅ |
| | Blame for the current line | ✅ |
| | Colors and keys for merge conflicts | ✅ |
| | Side-by-side diff with the last commit or an older one | ✅ |
| | Resizable splits, search match count and recent files | ✅ |
| | Move lines up and down, and letter keys for the whole file tree | ✅ |
| **M10: First official release** | Install scripts for Linux, macOS and Windows that also update Nelix | ✅ |
| | GitHub Releases as the only place to download Nelix | ✅ |
| | `27.01` published | ✅ |
