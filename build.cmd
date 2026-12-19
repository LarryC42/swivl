@echo off
setlocal

echo Building Swivl (release)...
cargo build --release
if errorlevel 1 (
    echo Build failed!
    exit /b 1
)

echo Copying swivl.exe to project root...
copy /Y "target\release\swivl.exe" "swivl.exe"
if errorlevel 1 (
    echo Copy failed!
    exit /b 1
)

echo Done: swivl.exe
