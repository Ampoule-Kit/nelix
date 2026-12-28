# Install Nelix

| System | Use |
| --- | --- |
| macOS | The [install script](#install-script) or [Homebrew](#homebrew) |
| Windows | The [install script](#install-script) |
| Debian, Ubuntu, Mint | The [install script](#install-script) or the [Debian package](#debian-package) |
| Other Linux systems | The [install script](#install-script), [Homebrew](#homebrew) or the [AppImage](#appimage) |

The install script and all packages come from the
[releases page](https://github.com/Ampoule-Kit/nelix/releases) on GitHub. Homebrew
downloads Nelix from there too.

When it is installed, [check that it works](#check-that-it-works).

## Install script

This installs the latest release, only for you. Run it again to [update](#update).

On Linux and macOS:

```sh
curl -fsSL https://github.com/Ampoule-Kit/nelix/releases/latest/download/install.sh | sh
```

It puts Nelix in `~/.local/lib/nelix` and the command in `~/.local/bin/nlx`. To
uninstall Nelix, delete both. On Linux it needs glibc 2.35 or newer, which Ubuntu
22.04, Debian 12 and Fedora 36 have.

On Windows, in PowerShell:

```powershell
irm https://github.com/Ampoule-Kit/nelix/releases/latest/download/install.ps1 | iex
```

It puts Nelix in `%LocalAppData%\Programs\nelix` and adds that folder to your `PATH`.
To uninstall Nelix, delete the folder and remove it from your `PATH`.

## Homebrew

With [Homebrew](https://brew.sh/) on macOS or Linux:

```sh
brew install ampoule-kit/tap/nelix
```

This installs Nelix from the project's own
[tap](https://github.com/Ampoule-Kit/homebrew-tap), which is a list of packages outside
Homebrew itself. It also sets up completion of `nlx` options for Bash, Zsh and Fish. On
Linux it needs the same glibc as the [install script](#install-script).

If you installed Nelix another way before, [remove that copy first](#update).

To install it by its short name, `nelix`, add the tap first. Homebrew asks you to
trust a tap that isn't its own:

```sh
brew tap ampoule-kit/tap
brew trust ampoule-kit/tap
brew install nelix
```

In a `Brewfile`:

```ruby
tap "ampoule-kit/tap", trusted: true
brew "ampoule-kit/tap/nelix"
```

To uninstall Nelix:

```sh
brew uninstall nelix
```

## Update

Nelix doesn't update itself. Update it the way you installed it:

- **Install script:** run the same command again. It replaces Nelix with the latest
  release. On Windows, close Nelix first.
- **Homebrew:** run `brew update`, then `brew upgrade nelix`. A new release can take a few
  hours to arrive there.
- **Debian package, AppImage or archive:** download the new one from the
  [releases page](https://github.com/Ampoule-Kit/nelix/releases), and install it in the
  same way. Delete the folder of an old archive before you unpack the new one there.

Your settings stay as they are, because they are in
[another folder](./configuration.md#config-files). `nlx --version` shows which version you
have.

To change to another way of installing, remove the old one first. Otherwise it may start
instead of the new one.

## Debian package

Download the `.deb` file for your processor from the
[releases page](https://github.com/Ampoule-Kit/nelix/releases), then install it:

```sh
sudo apt install ./nelix-*.deb
```

It needs Debian 12, Ubuntu 22.04 or newer. For an older system,
[build the package yourself](./building-from-source.md#build-a-debian-package).

## AppImage

Download the AppImage for your processor from the
[releases page](https://github.com/Ampoule-Kit/nelix/releases). Allow it to run,
and put it in a folder that is in your `PATH` under the name `nlx`:

```sh
chmod +x nelix-*.AppImage
mkdir -p ~/.local/bin
mv nelix-*.AppImage ~/.local/bin/nlx
```

## Archives

The [releases page](https://github.com/Ampoule-Kit/nelix/releases) has an archive
for Linux, macOS and Windows, each for x86-64 and Arm.

1. Unpack it where you want to keep it. Leave the `runtime` folder beside `nlx`,
   because Nelix looks for it there.
2. Add that folder to your `PATH`.

Your system may refuse to open what you downloaded in a browser. The next section
says what to do.

## If macOS or Windows warns you

Nelix isn't signed with a paid Apple or Microsoft certificate, so both systems warn
about files that a browser downloaded. The install script and Homebrew avoid this.
Otherwise, first [check the download](#check-a-download), then allow it.

**On macOS**, the message says that `nlx` can't be opened or that Apple couldn't
check it. Remove the mark that the browser put on the folder:

```sh
xattr -dr com.apple.quarantine path/to/the/unpacked/folder
```

Or try to start `nlx` once, then open System Settings, go to **Privacy & Security**,
and choose **Open Anyway** beside the message about `nlx`.

**On Windows**, a window says "Windows protected your PC". Choose **More info**, then
**Run anyway**. To avoid it, unblock the archive before you unpack it: right-click
it, choose **Properties**, tick **Unblock** and press **OK**.

## Check a download

`SHA256SUMS` on the releases page has the checksum of every file. Compare it with
the output of one of these:

```sh
sha256sum <file>        # Linux
shasum -a 256 <file>    # macOS
certutil -hashfile <file> SHA256  # Windows
```

With the [GitHub CLI](https://cli.github.com/) you can also check that a file was
built by the Nelix repository and nobody else:

```sh
gh attestation verify <file> --repo Ampoule-Kit/nelix
```

## Check that it works

```sh
nlx --health
```

This shows where Nelix keeps its files and what it found on your computer. If your
shell can't find `nlx`, open a new terminal, and check that the folder with `nlx` is
in your `PATH`.

Any modern terminal works. For all colors, use one that supports true color, such as
Alacritty, Ghostty, iTerm2, Kitty, WezTerm or Windows Terminal.

Next, spend [your first hour](./first-hour.md) with Nelix.
