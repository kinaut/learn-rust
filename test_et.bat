@echo off
setlocal EnableExtensions
pushd "%~dp0"
chcp 65001 >nul

where cargo >nul 2>nul
if not "%ERRORLEVEL%"=="0" (
    echo [HATA] Rust / Cargo kurulu degil. Kurulum: https://rustup.rs
    set "RC=1"
    goto :cikis
)

if not defined CARGO_TARGET_DIR (
    if defined LOCALAPPDATA (
        set "CARGO_TARGET_DIR=%LOCALAPPDATA%\rust-ogrenme\cargo-target"
    ) else (
        set "CARGO_TARGET_DIR=%TEMP%\rust-ogrenme\cargo-target"
    )
)

echo [1/3] Kod bicimi (rustfmt) kontrol ediliyor...
cargo fmt --all -- --check
set "RC=%ERRORLEVEL%"
if not "%RC%"=="0" goto :cikis

echo [2/3] Clippy kod kalitesi denetimi calistiriliyor...
cargo clippy --all-targets -- -D warnings
set "RC=%ERRORLEVEL%"
if not "%RC%"=="0" goto :cikis

echo [3/3] Tum birim ve simulasyon testleri calistiriliyor...
cargo test -- --nocapture
set "RC=%ERRORLEVEL%"

:cikis
if not "%RC%"=="0" if not defined CI pause
popd
endlocal & exit /b %RC%
