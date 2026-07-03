@echo off
cd /d "%~dp0"

REM Use VsDevCmd.bat to properly initialize the MSVC environment
call "C:\Program Files\Microsoft Visual Studio\18\Community\Common7\Tools\VsDevCmd.bat" -host_arch=x64 -arch=x64

REM Add MSVC tools to PATH explicitly
set "PATH=C:\Program Files\Microsoft Visual Studio\18\Community\VC\Tools\MSVC\14.51.36231\bin\Hostx64\x64;%PATH%"

REM Now compile with kernel mode flags
REM The /kernel flag is for kernel mode compilation
REM We need to include the WDK headers for kernel mode types

echo Compiling c_ddk_shim.c with kernel mode flags...
cl.exe /nologo /kernel /c /D _AMD64_ /D _M_AMD64 /D _WIN64 /I "C:\Program Files (x86)\Windows Kits\10\Include\10.0.26100.0\km" /I "C:\Program Files (x86)\Windows Kits\10\Include\10.0.26100.0\shared" c_ddk_shim.c

if %ERRORLEVEL% EQU 0 (
    echo.
    echo Compilation successful! c_ddk_shim.obj created.
) else (
    echo.
    echo Compilation failed!
    exit /b 1
)
