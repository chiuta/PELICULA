@echo off
rem PELICULA Portable - launcher for the graphical interface.
rem Keeps settings and library in the Data folder next to this file.
setlocal
set "PELICULA_HOME=%~dp0Data"
if not exist "%PELICULA_HOME%\" mkdir "%PELICULA_HOME%"
if not defined PELICULA_FFMPEG if exist "%~dp0App\ffmpeg\ffmpeg.exe" set "PELICULA_FFMPEG=%~dp0App\ffmpeg\ffmpeg.exe"
start "" "%~dp0App\PELICULA\pelicula-gui.exe" %*
endlocal
