$root = $PSScriptRoot
$local = Join-Path $root '.local'
$env:TEMP = $env:TMP = $env:TMPDIR = "$local\tmp"
$env:CARGO_HOME = "$local\cargo"
if (Test-Path "$local\rustup\settings.toml") {
  $env:RUSTUP_HOME = "$local\rustup"
}
$env:npm_config_cache = "$local\npm"
$env:LOCALAPPDATA = "$local\appdata"
$env:APPDATA = "$local\roaming"
$env:XDG_CACHE_HOME = "$local\cache"
$env:WEBVIEW2_USER_DATA_FOLDER = "$local\webview"
$env:PATH = "$env:CARGO_HOME\bin;$env:PATH"
$env:PSModuleAnalysisCachePath = "$local\ModuleAnalysisCache"
$env:PYTHONDONTWRITEBYTECODE = '1'
New-Item -ItemType Directory -Force -Path $env:TEMP,$env:LOCALAPPDATA,$env:APPDATA | Out-Null
