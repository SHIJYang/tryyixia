# Dot-source this file to use the repository-local Rust toolchain on this machine:
#   . .\tools\dev_env.ps1
$env:RUSTUP_HOME = "D:\Environment\rustup"
$env:CARGO_HOME = "D:\Environment\cargo"
$env:PATH = "D:\Environment\cargo\bin;$env:PATH"
Write-Host "Rust:" (rustc --version) "| Cargo:" (cargo --version)
