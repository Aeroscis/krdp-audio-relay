@echo off
setlocal EnableExtensions EnableDelayedExpansion

rem Build KRdp Audio Relay for Windows (release).
rem Builds: workspace (daemon + CLI) and the receiver GUI (ui-recv).
rem Usage: contrib\build-windows.bat

set "REPO=%~dp0.."
pushd "%REPO%" || exit /b 1

rem Locate rc.exe from the newest Windows SDK and pass it via RC_PATH so
rem winresource in ui-recv\build.rs does not rely on a registry lookup.
rem Delayed expansion is required inside blocks: ProgramFiles(x86) expands
rem to a value containing ")" which would close the block early.
if not defined RC_PATH set "SDK_BIN=%ProgramFiles(x86)%\Windows Kits\10\bin"
if not defined RC_PATH (
    for /f "delims=" %%D in ('dir /b /ad /o-n "!SDK_BIN!" 2^>nul') do (
        if exist "!SDK_BIN!\%%D\x64\rc.exe" (
            set "RC_PATH=!SDK_BIN!\%%D\x64\rc.exe"
            goto :rc_ready
        )
    )
)
:rc_ready
if defined RC_PATH (
    echo [build] RC_PATH=!RC_PATH!
) else (
    echo [build] WARNING: rc.exe not found under Windows Kits; ui-recv build may fail
)

echo [build] building workspace (release)...
cargo build --release --workspace
if errorlevel 1 goto :fail

echo [build] building receiver GUI (release)...
cargo build --release --manifest-path ui-recv\Cargo.toml
if errorlevel 1 goto :fail

echo [build] done:
echo   target\release\krdp-audio-relayd.exe
echo   target\release\krdp-audio-relay-recv.exe
echo   ui-recv\target\release\krdp-audio-relay-recv-gui.exe
popd
exit /b 0

:fail
echo [build] FAILED
popd
exit /b 1
