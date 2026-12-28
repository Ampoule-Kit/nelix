<div align="center">

<h1><img alt="Nelix" width="640" src="logo.svg"></h1>

**A text editor for the terminal that works straight after install.**

[![PR check](https://github.com/Ampoule-Kit/nelix/actions/workflows/pr-check.yml/badge.svg?branch=master)](https://github.com/Ampoule-Kit/nelix/actions)

</div>

![Nelix with the file tree on the left and a Rust file on the right, in which every use of one name is selected](./book/src/images/editor.png)

In Nelix, you select first and then act, so you always see what a command will change.

- **Edit in many places at once.** Every command works with several selections.
- **Work with code.** Go to definitions, complete, rename and format. Nelix installs what
  it needs for 15 common languages, and asks first.
- **Find your way.** Search files, text and symbols, browse the file tree, and fold what
  you don't need.
- **Set it up in a menu.** Every setting, theme and key is there, with an explanation.
- **Keep your work.** Open files follow changes by other programs, and nothing is
  overwritten without asking.

# Get started

On Linux and macOS:

```sh
curl -fsSL https://github.com/Ampoule-Kit/nelix/releases/latest/download/install.sh | sh
```

Or with [Homebrew](https://brew.sh/), on macOS or Linux:

```sh
brew install ampoule-kit/tap/nelix
```

On Windows, in PowerShell:

```powershell
irm https://github.com/Ampoule-Kit/nelix/releases/latest/download/install.ps1 | iex
```

To update, run the install script again, or `brew upgrade nelix`. You can
also download Nelix from the
[releases page](https://github.com/Ampoule-Kit/nelix/releases). The
[install guide](https://ampoule-kit.github.io/nelix/install.html) explains each way.

Then run `nlx --tutor`. It teaches the basics in half an hour. If something goes wrong,
please [report it](https://github.com/Ampoule-Kit/nelix/issues).

# Documentation

Everything is at **<https://ampoule-kit.github.io/nelix/>**. Good places to start:

- [Your first hour](https://ampoule-kit.github.io/nelix/first-hour.html)
- [Coming from Vim](https://ampoule-kit.github.io/nelix/from-vim.html)
- [All keys](https://ampoule-kit.github.io/nelix/keymap.html)

To help with Nelix, read [CONTRIBUTING.md](./docs/CONTRIBUTING.md).

# Roadmap

See the [roadmap](./ROADMAP.md) for what has been built, and what is planned.

# License

Nelix is licensed under the [Mozilla Public License 2.0](./LICENSE).

Nelix is an independent project derived from
[Helix](https://github.com/helix-editor/helix) (MPL-2.0). It is not affiliated
with or endorsed by the Helix project.
