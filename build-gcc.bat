@echo off
setlocal

where gcc >nul 2>nul
if errorlevel 1 (
    echo gcc.exe was not found. Add C:\msys64\ucrt64\bin to PATH and rerun build-gcc.bat.
    exit /b 1
)

gcc -std=c11 -Wall -Wextra -Wpedantic -Wshadow -g -Iinclude -o pass.exe ^
    src\main.c src\cmd.c src\config.c src\util.c src\path.c ^
    src\proc.c src\store.c src\gpg.c src\gitops.c src\clip.c ^
    src\tree.c
if errorlevel 1 exit /b 1

echo Built pass.exe with gcc
exit /b 0
