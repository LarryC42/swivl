@echo off
rem Increments the major version number of this project.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0version_step.ps1" major
exit /b %errorlevel%
