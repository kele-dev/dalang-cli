# Dalang CLI installer for Windows (PowerShell 5.1 or later).
#
#   powershell -ExecutionPolicy Bypass -c "irm https://raw.githubusercontent.com/kele-dev/dalang-cli/main/install/install.ps1 | iex"
#
# Settings (environment variables):
#   DALANG_VERSION         tag to install, for example v0.1.0 (default: latest release)
#   DALANG_INSTALL_DIR     where to put dalang.exe (default: %LOCALAPPDATA%\Programs\dalang\bin)
#   GITHUB_TOKEN           token for a private repository (also GH_TOKEN, or `gh auth token`)
#   DALANG_NO_MODIFY_PATH  set to leave your user PATH alone
#   NO_COLOR               set to turn colors off
#   DALANG_INSTALL_FROM    local folder that stands in for GitHub (tests only)
#
# The installer never asks questions and needs no administrator rights. It writes
# dalang.exe and, when the folder is not on PATH yet, adds it to your user PATH.

# Everything runs inside one script block so that `irm | iex` changes nothing in your
# session, and a failure prints one red line instead of closing the window.
try {
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    $Repo = 'kele-dev/dalang-cli'
    $Api = "https://api.github.com/repos/$Repo"
    $Bin = 'dalang.exe'

    # ---------- output ------------------------------------------------------

    $UseColor = -not $env:NO_COLOR
    function Write-Part([string]$Text, [string]$Color) {
        if ($UseColor -and $Color) { Write-Host $Text -ForegroundColor $Color -NoNewline }
        else { Write-Host $Text -NoNewline }
    }
    function Write-Banner {
        $art = @('       /\       ', '      /()\      ', '     / /\ \     ', '    /_/||\_\    ', '       ||       ')
        $txt = @(@('dalang', ' installer'), @('one CLI holds the strings, the others play', ''), @("github.com/$Repo", ''), @('', ''), @('', ''))
        Write-Host ''
        for ($i = 0; $i -lt $art.Count; $i++) {
            Write-Part $art[$i] 'DarkYellow'
            if ($i -eq 0) { Write-Part $txt[0][0] 'White'; Write-Part $txt[0][1] '' }
            elseif ($txt[$i][0]) { Write-Part $txt[$i][0] 'DarkGray' }
            Write-Host ''
        }
        Write-Host ''
    }
    function Step([string]$Msg) { Write-Part '>' 'Green'; Write-Host " $Msg" }
    function Warn([string]$Msg) { Write-Part '!' 'Yellow'; Write-Host " $Msg" }
    function Fail([string]$Msg) {
        Write-Part ([string][char]0x2717) 'Red'; Write-Host " $Msg"
        throw "dalang install failed: $Msg"
    }

    # ---------- helpers -----------------------------------------------------

    try { [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12 } catch {}

    $Token = $env:GITHUB_TOKEN
    if (-not $Token) { $Token = $env:GH_TOKEN }
    if (-not $Token -and (Get-Command gh -ErrorAction SilentlyContinue)) {
        try { $Token = (& gh auth token 2>$null) } catch { $Token = $null }
    }

    function Get-Remote([string]$Url, [string]$OutFile, [string]$Accept) {
        if ($env:DALANG_INSTALL_FROM) {
            if ($Url -match '/releases/(latest|tags/.+)$') { $name = 'release.json' } else { $name = $Url.Split('/')[-1] }
            Copy-Item -LiteralPath (Join-Path $env:DALANG_INSTALL_FROM $name) -Destination $OutFile
            return
        }
        if (-not $Accept) { $Accept = 'application/vnd.github+json' }
        $headers = @{ 'Accept' = $Accept; 'User-Agent' = 'dalang-installer' }
        if ($Token) { $headers['Authorization'] = "Bearer $Token" }
        Invoke-WebRequest -Uri $Url -Headers $headers -OutFile $OutFile -UseBasicParsing
    }

    # ---------- main --------------------------------------------------------

    Write-Banner

    $arch = $env:PROCESSOR_ARCHITEW6432
    if (-not $arch) { $arch = $env:PROCESSOR_ARCHITECTURE }
    switch ($arch) {
        'AMD64' { $target = 'x86_64-pc-windows-msvc' }
        'ARM64' { $target = 'x86_64-pc-windows-msvc' }  # runs under x64 emulation
        default { Fail "unsupported CPU: $arch (Dalang needs 64-bit Windows)" }
    }
    Step "detected Windows ($target)"
    if ($arch -eq 'ARM64') { Warn 'no ARM64 build yet, installing the x64 build (Windows runs it under emulation)' }

    $tmp = Join-Path ([IO.Path]::GetTempPath()) ("dalang-install-" + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        if ($env:DALANG_VERSION) { $relUrl = "$Api/releases/tags/$($env:DALANG_VERSION)" } else { $relUrl = "$Api/releases/latest" }
        $relFile = Join-Path $tmp 'release.json'
        try { Get-Remote $relUrl $relFile } catch {
            if (-not $Token) { Fail "could not read the release. While the repository is private, set GITHUB_TOKEN or sign in with 'gh auth login'" }
            Fail "could not read the release from GitHub"
        }
        $release = Get-Content -LiteralPath $relFile -Raw | ConvertFrom-Json
        $tag = $release.tag_name
        if (-not $tag) { Fail 'the release has no tag' }
        if ($env:DALANG_VERSION) { Step "release: $tag" } else { Step "latest release: $tag" }

        $archive = "dalang-cli-$target.zip"
        $asset = $release.assets | Where-Object { $_.name -eq $archive } | Select-Object -First 1
        if (-not $asset) { Fail "release $tag has no build for $target" }
        Step "downloading $archive"
        $zip = Join-Path $tmp $archive
        try { Get-Remote $asset.url $zip 'application/octet-stream' } catch { Fail 'download failed' }

        $sumAsset = $release.assets | Where-Object { $_.name -eq "$archive.sha256" } | Select-Object -First 1
        $sumFile = Join-Path $tmp "$archive.sha256"
        $haveSum = $false
        if ($sumAsset) { try { Get-Remote $sumAsset.url $sumFile 'application/octet-stream'; $haveSum = $true } catch {} }
        if ($haveSum) {
            $want = ((Get-Content -LiteralPath $sumFile -Raw).Trim() -split '\s+')[0].ToLowerInvariant()
            $got = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
            if ($want -ne $got) { Fail 'checksum does not match, the download may be damaged. Nothing was installed' }
            Step 'checksum verified'
        } else {
            Warn 'no checksum file in the release, not verified'
        }

        $unz = Join-Path $tmp 'x'
        Expand-Archive -LiteralPath $zip -DestinationPath $unz -Force
        $src = Get-ChildItem -LiteralPath $unz -Recurse -File -Filter $Bin | Select-Object -First 1
        if (-not $src) { Fail "the archive has no $Bin" }

        $dir = $env:DALANG_INSTALL_DIR
        if (-not $dir) { $dir = Join-Path $env:LOCALAPPDATA 'Programs\dalang\bin' }
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
        $dest = Join-Path $dir $Bin
        try { Copy-Item -LiteralPath $src.FullName -Destination $dest -Force } catch {
            Fail "could not write $dest. If dalang is running, close it and try again"
        }
        Step "installed $dest"

        $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
        $parts = @($userPath -split ';' | Where-Object { $_ }) + @($env:Path -split ';' | Where-Object { $_ })
        $onPath = $parts | Where-Object { $_.TrimEnd('\') -ieq $dir.TrimEnd('\') }
        if (-not $onPath) {
            if ($env:DALANG_NO_MODIFY_PATH) {
                Warn "$dir is not on your PATH. add it in Settings > System > About > Advanced system settings > Environment Variables"
            } else {
                if ($userPath) { $newPath = "$dir;$userPath" } else { $newPath = $dir }
                [Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
                $env:Path = "$dir;$env:Path"
                Step "added $dir to your user PATH"
                Warn 'open a new terminal so other windows see dalang'
            }
        }
    } finally {
        Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }

    Write-Host ''
    Write-Part 'ready.' 'Green'; Write-Host " run 'dalang' to get started."
    Write-Host ''
}
} catch {
    $msg = $_.Exception.Message
    if ($msg -notlike 'dalang install failed:*') {
        Write-Host ([string][char]0x2717) -ForegroundColor Red -NoNewline
        Write-Host " $msg"
    }
    $global:LASTEXITCODE = 1
}
