#!/usr/bin/env pwsh
# Build the buttre MSI installer via cargo-wix.
# Usage: ./build_installer.ps1 [-Version 0.6.3-alpha]
param(
    [string]$Version = ""
)

$ErrorActionPreference = "Stop"
$repoRoot = Resolve-Path "$PSScriptRoot\..\.."

# cargo-wix 0.3.x drives WiX v3's candle/light. WiX v3 is free (MS-RL) — the
# paid product is FireGiant's v4+, which cargo-wix cannot use anyway: v4
# replaced candle/light with a single `wix` CLI. Do not "upgrade" past v3 here.
function Resolve-WixBinPath {
    if (Get-Command candle.exe -ErrorAction SilentlyContinue) { return $null }  # already on PATH

    $candidates = @()
    if ($env:WIX) { $candidates += (Join-Path $env:WIX "bin") }
    $candidates += @(
        "${env:ProgramFiles(x86)}\WiX Toolset v3.14\bin"
        "${env:ProgramFiles(x86)}\WiX Toolset v3.11\bin"
        "$env:ProgramFiles\WiX Toolset v3.14\bin"
        "$env:ProgramFiles\WiX Toolset v3.11\bin"
    )
    foreach ($dir in $candidates) {
        if ($dir -and (Test-Path (Join-Path $dir "candle.exe"))) { return $dir }
    }

    # Guidance goes to the host, not into the exception: PowerShell collapses a
    # multi-line throw message into one unreadable line.
    Write-Host ""
    Write-Host "  WiX Toolset v3 not found - cargo-wix needs its candle.exe/light.exe." -ForegroundColor Yellow
    Write-Host ""
    Write-Host "      winget install --id WiXToolset.WiXToolset" -ForegroundColor Cyan
    Write-Host ""
    Write-Host "  WiX v3 is free and open source; only FireGiant's v4+ is paid, and" -ForegroundColor Gray
    Write-Host "  cargo-wix 0.3.x cannot use v4 regardless. Open a new shell after" -ForegroundColor Gray
    Write-Host "  installing so the WIX environment variable is visible." -ForegroundColor Gray
    Write-Host ""
    throw "WiX Toolset v3 not found"
}

Push-Location $repoRoot
try {
    Write-Host "==> Building buttre-platform release..."
    cargo build -p buttre-platform --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }

    $targetDir = Join-Path $repoRoot "target\release"
    $nomDb     = Join-Path $targetDir "buttre_nom.db"

    # The 32-bit text service, for 32-bit applications (Zalo) - TSF loads the
    # DLL into the application, so they cannot use the 64-bit one. Staged
    # beside the 64-bit build under the name the MSI and `--register-tsf`
    # expect (registration::X86_DLL_NAME).
    Write-Host "==> Building the 32-bit text service (i686)..."
    cargo build -p buttre-platform --release --lib --target i686-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) {
        throw "i686 build failed (exit $LASTEXITCODE) - run: rustup target add i686-pc-windows-msvc"
    }
    Copy-Item (Join-Path $repoRoot "target\i686-pc-windows-msvc\release\buttre_platform.dll") `
              (Join-Path $targetDir "buttre_platform_x86.dll") -Force

    # cargo-wix only forwards preprocessor defines to candle via -C/--compiler-arg;
    # args after `--` are NOT passed through.
    $wixArgs = @()
    $wixBin = Resolve-WixBinPath
    if ($wixBin) {
        Write-Host "==> WiX v3: $wixBin"
        $wixArgs += @("-b", $wixBin)
    }
    if (Test-Path $nomDb) {
        Write-Host "==> Nom DB found, including in MSI"
        $wixArgs += @("-C", "-dIncludeNomDb=1")
    } else {
        Write-Host "==> Nom DB not found, MSI will ship without it"
    }
    # Optional Nom fonts: offered by the MSI only when installers/fonts/fetch_fonts.py
    # staged them (font.meta is written last, after every hash matched). The ids
    # must match the IncludeFont_<id> blocks in product.wxs.
    $fontsDir = Join-Path $repoRoot "target\fonts"
    $stagedFonts = @("nomnatong", "jigmo") | Where-Object { Test-Path (Join-Path $fontsDir "$_\font.meta") }
    foreach ($id in $stagedFonts) {
        $wixArgs += @("-C", "-dIncludeFont_$id=1")
    }
    if ($stagedFonts) {
        Write-Host "==> Nom fonts staged, offered in MSI: $($stagedFonts -join ', ')"
        $wixArgs += @("-C", "-dIncludeNomFonts=1", "-C", "-dFontsDir=$fontsDir")
    } else {
        Write-Host "==> No Nom fonts staged (python installers/fonts/fetch_fonts.py), MSI will not offer them"
    }
    # UTF-8 database codepage for the Vietnamese strings (see buttre.wxl).
    $wxl = Join-Path $repoRoot "installers\windows\buttre.wxl"
    $wixArgs += @("-L", "-loc", "-L", $wxl)

    if ($Version -eq "") {
        # cargo pkgid returns something like path+file:///...#0.6.3-alpha
        $Version = (cargo pkgid -p buttre-platform) -replace '.*#', ''
    }

    # --install-version takes SemVer 3-part (strips pre-release suffix).
    # cargo-wix automatically defines $(var.Version) = this value for product.wxs.
    # Do NOT also pass -C "-dVersion=..." — candle rejects duplicate variable declarations.
    $semVer = $Version -replace '-.*$', ''  # e.g. "0.7.0"

    # cargo-wix resolves `include` paths relative to cwd, so run from the crate directory
    # where include = "../../installers/windows/product.wxs" resolves correctly.
    $crateDir  = Join-Path $repoRoot "crates\buttre-platform"
    $outputAbs = Join-Path $repoRoot "target\wix\buttre-$Version-x86_64.msi"
    New-Item -ItemType Directory -Force (Join-Path $repoRoot "target\wix") | Out-Null

    Push-Location $crateDir
    try {
        Write-Host "==> Building MSI v$Version (install-version: $semVer)..."
        cargo wix `
            --package buttre-platform `
            --nocapture `
            --output $outputAbs `
            --install-version $semVer `
            @wixArgs
        # $ErrorActionPreference does not cover native exit codes, and cargo-wix
        # reports candle/light failures that way — without this the script
        # announced an MSI it had not built.
        if ($LASTEXITCODE -ne 0) { throw "cargo wix failed with exit code $LASTEXITCODE" }
    }
    finally {
        Pop-Location
    }

    $msiPath = "target\wix\buttre-$Version-x86_64.msi"
    Write-Host ""
    Write-Host "==> MSI: $msiPath"
    Get-Item $msiPath | Select-Object Name, @{N='Size';E={"{0:N0} KB" -f ($_.Length / 1KB)}}
}
finally {
    Pop-Location
}
