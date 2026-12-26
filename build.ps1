param([string]$Iscc = "C:\Program Files (x86)\Inno Setup 6\ISCC.exe")
$ErrorActionPreference='Stop'
Push-Location $PSScriptRoot
try {
    if (Test-Path .tools/cargo/bin/cargo.exe) {
        $env:CARGO_HOME=(Resolve-Path .tools/cargo).Path
        $env:RUSTUP_HOME=(Resolve-Path .tools/rustup).Path
        $env:Path="$env:CARGO_HOME\bin;$env:Path"
    }
    npm ci
    if ($LASTEXITCODE) {throw 'npm ci failed'}
    npm run build
    if ($LASTEXITCODE) {throw 'Vue build failed'}
    npm test
    if ($LASTEXITCODE) {throw 'UI tests failed'}
    cargo test --locked --release -p webdav-agent
    if ($LASTEXITCODE) {throw 'Agent tests failed'}
    cargo build --release --locked
    if ($LASTEXITCODE) {throw 'Rust build failed'}
    New-Item -Type Directory -Force release | Out-Null
    Compress-Archive -Path target/release/webdav-agent.exe,target/release/webdav-ui.exe,LICENSE -DestinationPath release/WebDAVDrive-3.2.0-x64.zip -Force
    & $Iscc /Qp installer\WebDAVDrive.iss
    if ($LASTEXITCODE) {throw 'ISCC failed'}
} finally {Pop-Location}
