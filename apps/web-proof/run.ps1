# Run from the repository root with wasm-bindgen-cli 0.2.129 on PATH.
param([ipaddress]$Address = "0.0.0.0", [switch]$BuildOnly)

$ErrorActionPreference = 'Stop'
$manifest = 'apps/web-proof/Cargo.toml'
$site = 'apps/web-proof/target/site'
$metadata = cargo +stable metadata --manifest-path $manifest --locked --format-version 1 --no-deps | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Cargo metadata failed' }

cargo +stable build --manifest-path $manifest --locked --release --target wasm32-unknown-unknown
if ($LASTEXITCODE) { throw 'WASM build failed' }

$module = Join-Path $metadata.target_directory 'wasm32-unknown-unknown/release/mt_web_proof.wasm'
wasm-bindgen --target web --out-dir $site $module
if ($LASTEXITCODE) { throw 'wasm-bindgen failed' }

Copy-Item site/public/favicon.ico $site
Copy-Item apps/web-proof/index.html $site
cargo run --locked -p mt-desktop -- --web-frame "$site/frame.json"
if ($LASTEXITCODE) { throw 'Preparing the PC frame failed' }
if ($BuildOnly) { return }
Write-Host "Open http://127.0.0.1:8787/ Private LAN only. Use /?auto or /?control for comparison."
python -m http.server 8787 --bind $Address --directory $site
