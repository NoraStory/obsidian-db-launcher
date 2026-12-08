param(
  [string]$Version = "0.1.0"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

Write-Host "[1/4] 构建主程序（release，不生成 NSIS）..."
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

Write-Host "[2/4] 构建独立卸载入口..."
Push-Location $PSScriptRoot
try {
  cargo build --release --manifest-path "uninstaller\Cargo.toml"
} finally {
  Pop-Location
}

Write-Host "[3/4] 构建安装器前端..."
Push-Location $PSScriptRoot
try {
  if (!(Test-Path "node_modules")) {
    npm install
  }
  npm run build

  Write-Host "[4/4] 构建安装器可执行文件..."
  cargo build --release --manifest-path "src-tauri\Cargo.toml"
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
