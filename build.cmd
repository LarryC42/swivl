@echo off
setlocal

rem Every build gets the next build number (build_number.txt), saved once the build succeeds.
set "BUILD_FILE=%~dp0build_number.txt"
set "BUILD_NUMBER=0"
if exist "%BUILD_FILE%" set /p BUILD_NUMBER=<"%BUILD_FILE%"
set /a BUILD_NUMBER+=1
set "BUILD_VERSION="
for /f "tokens=3 delims= " %%v in ('findstr /b /c:"version = " "%~dp0Cargo.toml"') do if not defined BUILD_VERSION set "BUILD_VERSION=%%~v"

echo Building Swivl (release)...
cargo build --release
if errorlevel 1 (
    echo Build failed!
    exit /b 1
)
>"%BUILD_FILE%" echo %BUILD_NUMBER%
echo Version %BUILD_VERSION%.%BUILD_NUMBER%

echo Copying swivl.exe to project root...
copy /Y "target\release\swivl.exe" "swivl.exe"
if errorlevel 1 (
    echo Copy failed!
    exit /b 1
)

rem Install to %USERPROFILE%\.local\bin as well. Windows locks a program while it runs.
set "INSTALL_DIR=%USERPROFILE%\.local\bin"
if not exist "%INSTALL_DIR%\" mkdir "%INSTALL_DIR%"
for %%F in (swivl.exe) do copy /y "%~dp0%%F" "%INSTALL_DIR%\%%F" >nul || (
    echo Could not copy %%F to %INSTALL_DIR%. Is it running?
    exit /b 1
)

echo Done: swivl.exe
