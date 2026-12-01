$ErrorActionPreference = "Stop"

$runtimeDir = Join-Path $PSScriptRoot ".runtime"
New-Item -ItemType Directory -Force -Path $runtimeDir | Out-Null

$edKey = Join-Path $runtimeDir "id_ed25519"
if (-not (Test-Path $edKey)) {
    Write-Output "Generating Ed25519 test key (no passphrase)..."
    ssh-keygen -t ed25519 -N '""' -C "termpulse-test-ed25519" -f $edKey | Out-Null
}

$edEncKey = Join-Path $runtimeDir "id_ed25519_enc"
if (-not (Test-Path $edEncKey)) {
    Write-Output "Generating encrypted Ed25519 test key (passphrase: keypass)..."
    ssh-keygen -t ed25519 -N "keypass" -C "termpulse-test-ed25519-enc" -f $edEncKey | Out-Null
}

$rsaKey = Join-Path $runtimeDir "id_rsa"
if (-not (Test-Path $rsaKey)) {
    Write-Output "Generating RSA-3072 test key (no passphrase)..."
    ssh-keygen -t rsa -b 3072 -N '""' -C "termpulse-test-rsa" -f $rsaKey | Out-Null
}

Write-Output "Test keys ready in $runtimeDir"
Get-ChildItem $runtimeDir | Select-Object Name, Length
