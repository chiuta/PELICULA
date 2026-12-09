@echo off
rem PELICULA Portable - command line. Example: PELICULAPortable-cli.cmd doctor
setlocal
set "PELICULA_HOME=%~dp0Data"
if not exist "%PELICULA_HOME%\" mkdir "%PELICULA_HOME%"
if not defined PELICULA_FFMPEG if exist "%~dp0App\ffmpeg\ffmpeg.exe" set "PELICULA_FFMPEG=%~dp0App\ffmpeg\ffmpeg.exe"
"%~dp0App\PELICULA\pelicula.exe" %*
endlocal & exit /b %ERRORLEVEL%
