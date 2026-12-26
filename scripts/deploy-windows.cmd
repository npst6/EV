@echo off
chcp 65001 >nul
setlocal EnableExtensions

title EnVi - Phat hanh 1-Click (Windows)
cd /d "%~dp0.."

echo ========================================================
echo   EnVi - Phat hanh tu dong 1-Click (Giu khoa ngoai GitHub)
echo ========================================================
echo.

REM 1. Tim Python 3
set "PY="
where python >nul 2>nul && set "PY=python"
if not defined PY (
    where py >nul 2>nul && set "PY=py -3"
)
if not defined PY (
    echo [LOI] Khong tim thay Python 3 trong PATH.
    pause
    exit /b 1
)

REM 2. Tim OpenSSL (uu tien Git for Windows)
set "OPENSSL="
if exist "C:\Program Files\Git\usr\bin\openssl.exe" set "OPENSSL=C:\Program Files\Git\usr\bin\openssl.exe"
if not defined OPENSSL if exist "C:\Program Files\Git\mingw64\bin\openssl.exe" set "OPENSSL=C:\Program Files\Git\mingw64\bin\openssl.exe"
if not defined OPENSSL if exist "C:\Program Files (x86)\Git\usr\bin\openssl.exe" set "OPENSSL=C:\Program Files (x86)\Git\usr\bin\openssl.exe"
if not defined OPENSSL (
    for /f "delims=" %%I in ('where openssl 2^>nul') do if not defined OPENSSL set "OPENSSL=%%I"
)

REM 3. Kiem tra khoa ky ~/.vnkey-signing/update.key (neu chua co thi giai ma tu tep .enc)
set "KEY_DIR=%USERPROFILE%\.vnkey-signing"
set "KEY_FILE=%KEY_DIR%\update.key"
if not exist "%KEY_FILE%" (
    echo [!] Chua tim thay khoa ky: %KEY_FILE%
    if not defined OPENSSL (
        echo [LOI] Khong tim thay openssl.exe de giai ma tep .enc. Hay cai Git for Windows.
        pause
        exit /b 1
    )
    set /p "ENC_PATH=Keo tha hoac nhap duong dan tep khoa sao luu (.enc): "
    if not defined ENC_PATH (
        echo [HUY] Chua nhap tep .enc.
        pause
        exit /b 1
    )
    set "ENC_PATH=%ENC_PATH:"=%"
    if not exist "%ENC_PATH%" (
        echo [LOI] Khong tim thay tep: %ENC_PATH%
        pause
        exit /b 1
    )
    if not exist "%KEY_DIR%" mkdir "%KEY_DIR%"
    echo ==^> Dang giai ma khoa ky (nhap mat khau ben duoi)...
    "%OPENSSL%" enc -d -aes-256-cbc -pbkdf2 -in "%ENC_PATH%" -out "%KEY_FILE%"
    if errorlevel 1 (
        del /f /q "%KEY_FILE%" 2>nul
        echo [LOI] Giai ma that bai (sai mat khau hoac sai tep).
        pause
        exit /b 1
    )
    icacls "%KEY_FILE%" /inheritance:r /grant:r "%USERNAME%:R" >nul 2>nul
    echo ==^> Da khoi phuc khoa ky va khoa quyen doc rieng cho %USERNAME%.
    echo.
)

REM 4. Xac thuc khoa ky khop voi UPDATE_PUBLIC_KEY trong ma nguon
%PY% scripts\sign-release.py --check-key
if errorlevel 1 (
    echo [LOI] Khoa ky khong hop le. Dung an toan.
    pause
    exit /b 1
)

REM 5. Hoi 1 dong mo ta thay doi (Enter de dung mac dinh)
set "DESC="
set /p "DESC=Mo ta thay doi (bam Enter de dung mac dinh): "
if not defined DESC set "DESC=Cap nhat EnVi"

echo.
echo ==^> Dong bo nhanh main...
git switch main
if errorlevel 1 (
    echo [LOI] Khong chuyen duoc sang nhanh main.
    pause
    exit /b 1
)
git pull --ff-only
if errorlevel 1 (
    echo [LOI] Khong keo duoc main moi nhat (hay kiem tra thay doi cuc bo).
    pause
    exit /b 1
)

echo.
echo ==^> Bat dau phat hanh (tang patch, doi CI 3 he dieu hanh, tu dong ky)...
%PY% scripts\release.py patch "%DESC%"
if errorlevel 1 (
    echo.
    echo [LOI] Phat hanh that bai. Xem chi tiet phia tren.
    pause
    exit /b 1
)

echo.
echo ========================================================
echo   HOAN TAT! Ban moi da len GitHub Release va da ky.
echo ========================================================
pause
exit /b 0
