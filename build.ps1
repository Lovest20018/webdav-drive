param([string]$Iscc = "C:\Program Files (x86)\Inno Setup 6\ISCC.exe")
$ErrorActionPreference='Stop'
Push-Location $PSScriptRoot
try {
    if (Test-Path .tools/cargo/bin/cargo.exe) {
        $env:CARGO_HOME=(Resolve-Path .tools/cargo).Path
        $env:RUSTUP_HOME=(Resolve-Path .tools/rustup).Path
        $env:Path="$env:CARGO_HOME\bin;$env:Path"
    }
    node scripts/version.mjs
    if ($LASTEXITCODE) {throw 'Version sync failed'}
    $version=(Get-Content package.json -Raw | ConvertFrom-Json).version
    $base="WebDAVDrive-$version-x64"
    npm ci
    if ($LASTEXITCODE) {throw 'npm ci failed'}
    npm run build
    if ($LASTEXITCODE) {throw 'Vue build failed'}
    npm test
    if ($LASTEXITCODE) {throw 'UI tests failed'}
    cargo test --locked --release --workspace
    if ($LASTEXITCODE) {throw 'Rust tests failed'}
    cargo build --release --locked
    if ($LASTEXITCODE) {throw 'Rust build failed'}
    foreach ($exe in 'webdav-agent.exe','webdav-ui.exe') {
        $info=(Get-Item "target/release/$exe").VersionInfo
        if ("$($info.FileMajorPart).$($info.FileMinorPart).$($info.FileBuildPart)" -ne $version) {
            throw "File version mismatch: $exe"
        }
    }
    New-Item -Type Directory -Force release | Out-Null
    Compress-Archive -Path target/release/webdav-agent.exe,target/release/webdav-ui.exe,LICENSE -DestinationPath "release/$base.zip" -Force
    & $Iscc /Qp "/DAppVer=$version" installer\WebDAVDrive.iss
    if ($LASTEXITCODE) {throw 'ISCC failed'}
    $sums=foreach ($file in "$base-Setup.exe","$base.zip") {
        $hash=(Get-FileHash "release/$file" -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $file"
    }
    $sums | Set-Content release/SHA256SUMS.txt -Encoding ascii
} finally {Pop-Location}
