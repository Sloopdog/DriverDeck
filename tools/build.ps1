# Build a portable executable without embedding local checkout or Cargo paths.
$ErrorActionPreference = "Stop"
Push-Location (Join-Path $PSScriptRoot "..")
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
try {
    $flags = @()
    $paths = @($HOME, $env:CARGO_HOME, $env:RUSTUP_HOME, (Get-Location).Path)
    foreach ($path in $paths) {
        if ($path) {
            $flags += "--remap-path-prefix=$path=/build"
            $flags += "--remap-path-prefix=$($path.Replace('\','/'))=/build"
        }
    }
    $flags += "-C"
    $flags += "target-feature=+crt-static"
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    cargo build --release --locked --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw "Build failed" }
    $exe = "target\x86_64-pc-windows-msvc\release\driverdeck.exe"
    $bytes = [IO.File]::ReadAllBytes((Resolve-Path $exe))
    # Check UTF-8 and both possible alignments for UTF-16LE strings.
    foreach ($offset in @(-1, 0, 1)) {
        if ($offset -eq -1) {
            $str = [Text.Encoding]::UTF8.GetString($bytes)
        } else {
            $str = [Text.Encoding]::Unicode.GetString($bytes, $offset, $bytes.Length - $offset)
        }
        foreach ($token in @($HOME, '\Users\', '/Users/')) {
            if ($token.Length -ge 4 -and $str.IndexOf($token, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
                throw "Potential local path or user name detected in executable. Review before distribution."
            }
        }
        # Match complete names, not incidental fragments of compiler symbols.
        foreach ($name in @($env:USERNAME, $env:COMPUTERNAME)) {
            if ($name.Length -ge 4 -and $str -match ('(?<![a-z0-9])' + [regex]::Escape($name) + '(?![a-z0-9])')) {
                throw "Potential account or machine name detected. Review before distribution."
            }
        }
    }
    $out = New-Item -ItemType Directory -Force "dist"
    $destination = Join-Path $out "DriverDeck.exe"
    if (!(Test-Path -LiteralPath $destination) -or
        (Get-FileHash $destination).Hash -ne (Get-FileHash $exe).Hash) {
        Copy-Item -LiteralPath $exe -Destination $destination
    }
    $bundle = Join-Path $out "DriverDeck-windows-x64.zip"
    Compress-Archive -LiteralPath "dist\DriverDeck.exe","LICENSE","THIRD-PARTY-NOTICES.txt","README.md" -DestinationPath $bundle -Force
    $archive = [IO.Compression.ZipFile]::Open($bundle, [IO.Compression.ZipArchiveMode]::Update)
    try {
        [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,
            (Resolve-Path "docs\preview.png").Path, "docs/preview.png") | Out-Null
    } finally {
        $archive.Dispose()
    }
    $hash = (Get-FileHash -Algorithm SHA256 $bundle).Hash.ToLowerInvariant()
    "$hash  DriverDeck-windows-x64.zip" | Set-Content "dist\SHA256SUMS.txt" -Encoding ASCII
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags
    Pop-Location
}
