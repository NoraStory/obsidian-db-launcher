param(
  [string]$Version = "0.1.0"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

Write-Host "[1/3] 构建主程序（release，不生成 NSIS）..."
Push-Location $root
try {
  npm run tauri -- build --no-bundle
} finally {
  Pop-Location
}

$payload = Join-Path $root "src-tauri\target\release\obsidian-db.exe"
if (!(Test-Path $payload)) {
  throw "主程序构建失败：找不到 $payload"
}

Write-Host "[2/3] 构建独立卸载入口..."
Push-Location $PSScriptRoot
try {
  cargo build --release --manifest-path "uninstaller\Cargo.toml"
} finally {
  Pop-Location
}

Write-Host "[3/3] 构建安装器（Tauri CLI，嵌入前端资源）..."
Push-Location $PSScriptRoot
try {
  if (!(Test-Path "node_modules")) {
    npm install
  }
  npm run tauri -- build --no-bundle
} finally {
  Pop-Location
}

$artifacts = Join-Path $root "release"
New-Item -ItemType Directory -Force $artifacts | Out-Null
$output = Join-Path $artifacts "Obsidian-DB-Setup-$Version.exe"
$source = Join-Path $PSScriptRoot "src-tauri\target\release\obsidian-db-installer.exe"
Copy-Item $source $output -Force

$hash = (Get-FileHash $output -Algorithm SHA256).Hash.ToLower()
Set-Content -Path "$output.sha256" -Value "$hash  Obsidian-DB-Setup-$Version.exe" -Encoding ascii

Write-Host ""
Write-Host "安装包：$output"
Write-Host "SHA-256：$hash"
