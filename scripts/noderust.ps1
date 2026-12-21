param(
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$ArgsList
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
# Append (do NOT prepend!) Scoop MinGW binutils so as.exe/dlltool.exe are found
# without shadowing rustup's self-contained x86_64-pc-windows-gnu linker.
$MinGwBinutils = Join-Path $env:USERPROFILE "scoop\apps\mingw\current\mingw64\x86_64-w64-mingw32\bin"
if (Test-Path $MinGwBinutils) {
    $env:PATH = "$env:PATH;$MinGwBinutils"
}

Push-Location $RepoRoot
try {
    if ($ArgsList.Count -eq 0) {
        cargo run --release --bin node-rust -- --help
    } elseif ($ArgsList[0] -eq "test") {
        cargo test --workspace
    } elseif ($ArgsList[0] -eq "build") {
        cargo build --release --workspace
    } elseif ($ArgsList[0] -eq "build-src") {
        cargo build --release -p node-rust-src
    } elseif ($ArgsList[0] -eq "src") {
        $srcExe = Join-Path $RepoRoot "target\release\node-rust-src.exe"
        if (Test-Path $srcExe) {
            $rest = @()
            if ($ArgsList.Count -gt 1) { $rest = $ArgsList[1..($ArgsList.Count - 1)] }
            if ($rest.Count -gt 0) {
                Start-Process -FilePath $srcExe -ArgumentList $rest
            } else {
                Start-Process -FilePath $srcExe
            }
        } else {
            cargo build --release -p node-rust-src
            if ($LASTEXITCODE -eq 0 -and (Test-Path $srcExe)) {
                Start-Process -FilePath $srcExe
            }
        }
    } else {
        cargo run --release --bin node-rust -- @ArgsList
    }
    exit $LASTEXITCODE
} finally {
    Pop-Location
}
