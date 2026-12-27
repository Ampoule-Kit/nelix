# Installs Nelix for the current user on Windows, or updates it:
#
#   irm https://github.com/MorneVenter/nelix/releases/latest/download/install.ps1 | iex
#
# It puts Nelix in %LocalAppData%\Programs\nelix and adds that folder to the user's PATH. Remove
# both to uninstall.
#
# This has to work in Windows PowerShell 5.1, which every Windows has. Keep it in ASCII, because
# that version reads other characters wrong.

# In a block, so that nothing runs if the download of this script is cut off, and so that no
# setting stays behind in the terminal. For the same reason it never calls `exit`.
& {
    $ErrorActionPreference = 'Stop'

    # The release workflow fills this in.
    $version = '@VERSION@'
    $url = $env:NELIX_DOWNLOAD_URL
    if (-not $url) { $url = "https://github.com/MorneVenter/nelix/releases/download/$version" }

    $programs = Join-Path $env:LOCALAPPDATA 'Programs'
    $app = Join-Path $programs 'nelix'

    function Fail($reason) { throw "Nelix was not installed: $reason" }

    function Download($name, $target) {
        try {
            (New-Object Net.WebClient).DownloadFile("$url/$name", $target)
        } catch {
            Fail "could not download $url/$name. $($_.Exception.GetBaseException().Message)"
        }
    }

    # Unlike Move-Item, this moves everything or nothing. A virus scanner can hold on to new files
    # for a moment, so it tries for a few seconds.
    function Move-Folder($from, $to) {
        for ($try = 1; ; $try++) {
            try {
                return [IO.Directory]::Move($from, $to)
            } catch {
                if ($try -eq 10) { throw }
                Start-Sleep -Milliseconds 500
            }
        }
    }

    # Adds the folder at the start of the user's PATH. Returns whether it was missing.
    function Add-ToPath($folder) {
        $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
        try {
            # Keep variables such as %USERPROFILE% in it as they are.
            $path = [string]$key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
            if (($path -split ';') -contains $folder) { return $false }
            $key.SetValue('Path', (@($folder, $path) -ne '' -join ';'), 'ExpandString')
        } finally {
            $key.Dispose()
        }
        # Changing any variable this way tells Windows to give new terminals the new PATH.
        [Environment]::SetEnvironmentVariable('NELIX_INSTALL', $null, 'User')
        return $true
    }

    # What Windows runs on. A program for another processor sees that one in its own variables.
    $processor = [Environment]::GetEnvironmentVariable('PROCESSOR_ARCHITECTURE', 'Machine')
    $arch = switch ($processor) {
        'AMD64' { 'x86_64' }
        'ARM64' { 'aarch64' }
        default { Fail "there is no package for $processor processors" }
    }
    $name = "nelix-$version-$arch-windows"

    if ((Test-Path $app) -and -not (Test-Path "$app\nlx.exe")) {
        Fail "$app already exists and is not from this script. Remove it first"
    }

    # An older Windows doesn't offer this by itself, and GitHub needs it.
    [Net.ServicePointManager]::SecurityProtocol =
        [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    # Beside the final place, so that moving it there can't stop halfway.
    $work = Join-Path $programs "nelix-install.$([IO.Path]::GetRandomFileName())"
    New-Item -ItemType Directory -Force $work | Out-Null
    try {
        Write-Host "Downloading Nelix $version for $arch-windows"
        Download 'SHA256SUMS' "$work\SHA256SUMS"
        Download "$name.zip" "$work\$name.zip"
        $line = Get-Content "$work\SHA256SUMS" | Where-Object { $_.EndsWith("  $name.zip") }
        if (-not $line) { Fail "the list of checksums does not contain $name.zip" }
        if ((Get-FileHash -Algorithm SHA256 "$work\$name.zip").Hash -ne ($line -split ' ')[0]) {
            Fail 'the download is damaged: its checksum is wrong'
        }

        # Much faster than Expand-Archive for this many files.
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [IO.Compression.ZipFile]::ExtractToDirectory("$work\$name.zip", $work)
        & "$work\$name\nlx.exe" --version | Out-Null
        if ($LASTEXITCODE -ne 0) { Fail 'it does not run on this system' }

        $update = Test-Path $app
        if ($update) {
            try {
                Move-Folder $app "$work\old"
            } catch {
                Fail "$app is in use. Close Nelix in every terminal, then try again"
            }
        }
        try {
            Move-Folder "$work\$name" $app
        } catch {
            if ($update) { Move-Folder "$work\old" $app }
            Fail "could not write to $app. $($_.Exception.GetBaseException().Message)"
        }
    } finally {
        Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $work
    }

    $other = Get-Command nlx -CommandType Application -All -ErrorAction Ignore |
        Where-Object { $_.Source -ne "$app\nlx.exe" } | Select-Object -First 1
    $added = Add-ToPath $app
    if (($env:Path -split ';') -notcontains $app) { $env:Path = "$app;$env:Path" }

    Write-Host "Installed Nelix $version. Start it with: nlx"
    if ($added) { Write-Host 'Terminals that were already open only find it after you open them again.' }
    if ($other) {
        Write-Host "There is another Nelix at $($other.Source). Remove it, or it may start instead of this one."
    }
}
