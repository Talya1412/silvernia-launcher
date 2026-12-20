@echo off
setlocal
title Silver Palace - Disable Ray Tracing
set "GAME=%~1"

if "%GAME%"=="" (
    for %%D in (C D E F G) do (
        if exist "%%D:\SilverPalaceLauncherGlobal\Silver Palace\SilverPalace\Binaries\Win64\SilverPalaceClient-Win64-Shipping.exe" (
            set "GAME=%%D:\SilverPalaceLauncherGlobal\Silver Palace"
        ) else if exist "%%D:\Silver Palace\SilverPalace\Binaries\Win64\SilverPalaceClient-Win64-Shipping.exe" (
            set "GAME=%%D:\Silver Palace"
        )
    )
)

if "%GAME%"=="" (
    set /p "GAME=Enter your Silver Palace install folder (e.g. D:\SilverPalaceLauncherGlobal\Silver Palace): "
)

set "GAME=%GAME:"=%"
echo Target folder: %GAME%
echo Make sure Silver Palace is closed before continuing. Other graphics settings will be preserved.
choice /C YN /M "Disable Ray Tracing (sg.RayTracingQuality=0, r.RayTracing.EnableinGame=False)?"
if errorlevel 2 exit /b 0

powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "$ErrorActionPreference='Stop'; if(Get-Process -Name 'SilverPalaceClient*' -ErrorAction SilentlyContinue){throw 'Please close Silver Palace first.'}; $root=Join-Path '%GAME%' 'SilverPalace\Saved'; $ini=Join-Path $root 'Config\WindowsClient\GameUserSettings.ini'; $gfx=Join-Path $root 'LocalCache\GraphicsQuality.json'; $utf=[System.Text.UTF8Encoding]::new($false); if(!(Test-Path -LiteralPath $ini)){throw \"GameUserSettings.ini not found at $ini\"}; $a=[IO.File]::ReadAllText($ini); $a=$a -replace '(?m)^sg\.RayTracingQuality=\d+(?=\r?$)','sg.RayTracingQuality=0'; $a=$a -replace '(?m)^r\.RayTracing\.EnableinGame=True(?=\r?$)','r.RayTracing.EnableinGame=False'; [IO.File]::WriteAllText($ini,$a,$utf); if(Test-Path -LiteralPath $gfx){$b=[IO.File]::ReadAllText($gfx); $k=[char]34+'RayTracingEnabled'+[char]34; $b=$b -replace ('('+$k+'\s*:\s*)true\b'),'$1false'; [IO.File]::WriteAllText($gfx,$b,$utf)}; Write-Host 'Ray Tracing disabled successfully.' -ForegroundColor Green"
if errorlevel 1 (
    echo Failed to update configuration. Please verify the game folder path.
    pause
    exit /b 1
)
pause
exit /b 0
