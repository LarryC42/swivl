@echo off
rem Increments the minor version number of this project.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0version_step.ps1" minor
exit /b %errorlevel%
