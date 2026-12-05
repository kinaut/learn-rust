@echo off
setlocal EnableExtensions
pushd "%~dp0"
chcp 65001 >nul

where cargo >nul 2>nul
if not "%ERRORLEVEL%"=="0" (
    echo [HATA] "cargo" bulunamadi. Rust kurulu degil veya PATH icinde yok.
    echo        Kurulum: https://rustup.rs
    echo        Not: Windows uzerinde "Desktop development with C++" secenegini de onaylayin.
    set "RC=1"
    goto :cikis
)

where rustc >nul 2>nul
if not "%ERRORLEVEL%"=="0" (
    echo [HATA] "rustc" derleyicisi bulunamadi. Terminali kapatip yeniden acmayi deneyin.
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
if not exist "%CARGO_TARGET_DIR%" echo Ilk calistirmada derleme birkac saniye surebilir, lutfen bekleyin...

cargo run --release --quiet -- %*
set "RC=%ERRORLEVEL%"

:cikis
if not "%RC%"=="0" if not defined CI pause
popd
endlocal & exit /b %RC%
