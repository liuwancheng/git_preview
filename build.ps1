Set-Location $PSScriptRoot -ErrorAction Stop
. .\project-env.ps1
if (-not (Test-Path node_modules\.bin\vite.cmd)) {
  npm.cmd ci
  if ($LASTEXITCODE) { exit $LASTEXITCODE }
}
npm.cmd run build
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo build --release --locked --features custom-protocol --manifest-path src-tauri/Cargo.toml
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Copy-Item -LiteralPath src-tauri\target\release\git-preview.exe -Destination GitPreview.exe -Force -ErrorAction Stop
Write-Output "Built $PSScriptRoot\GitPreview.exe"
