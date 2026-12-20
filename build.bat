@echo off
setlocal

rem Build with MSVC from a "x64 Native Tools Command Prompt for VS 2022"
rem or any shell where vcvars64.bat has already been run.

where cl >nul 2>nul
if errorlevel 1 (
    echo cl.exe was not found. Open "x64 Native Tools Command Prompt for VS 2022" and rerun build.bat.
    exit /b 1
)

if not exist build mkdir build

cl /nologo /W4 /std:c11 /utf-8 /Zi /Od /Iinclude /Fe:pass.exe /Fo:build\ ^
    src\main.c src\cmd.c src\config.c src\util.c src\path.c ^
    src\proc.c src\store.c src\gpg.c src\gitops.c src\clip.c ^
    src\tree.c
if errorlevel 1 exit /b 1

echo Built pass.exe with MSVC
exit /b 0
