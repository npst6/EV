@echo off
chcp 65001 >nul
setlocal EnableDelayedExpansion
title EnVi 1-Click Deploy (Windows)

:: Di chuyển về thư mục gốc repo EnVi (cha của scripts\)
cd /d "%~dp0.."

:: Tự bổ sung Git Bash, OpenSSL, GitHub CLI và Rust vào PATH phiên hiện tại
set "PATH=%USERPROFILE%\.cargo\bin;C:\Program Files\Git\bin;C:\Program Files\Git\usr\bin;C:\Program Files\GitHub CLI;%PATH%"

:: Tìm trình thông dịch Python 3 (hỗ trợ cả python lẫn py -3)
set "PY_CMD="
where python >nul 2>&1 && set "PY_CMD=python"
if not defined PY_CMD (
    where py >nul 2>&1 && set "PY_CMD=py -3"
)
if not defined PY_CMD (
    echo [LOI] Khong tim thay Python 3. Cai Python 3 roi chay lai.
    pause
    exit /b 1
)

:: Nếu máy mới chưa có khóa ký, cho giải mã tự động ngay từ tệp .enc trên Drive
set "KEY_FILE=%USERPROFILE%\.vnkey-signing\update.key"
if not exist "%KEY_FILE%" (
    echo.
    echo [LAN DAU] Chua tim thay khoa ky tai "%KEY_FILE%".
    echo Hay tai vnkey-signing.tar.gz.enc tu Drive (Data_Tung/EnVi-Deploy-Kit),
    echo sau do keo tha tep .enc vao cua so nay roi bam Enter:
    set /p "ENC_FILE=> Tep .enc: "
    set "ENC_FILE=!ENC_FILE:"=!"
    if not exist "!ENC_FILE!" (
        echo [LOI] Khong tim thay tep "!ENC_FILE!".
        pause
        exit /b 1
    )
    echo Nhap mat khau giai ma (khong hien ky tu):
    bash -c "openssl enc -d -aes-256-cbc -pbkdf2 -iter 600000 -in \"$1\" | tar -xzf - -C \"$HOME\"" -- "!ENC_FILE!"
    if errorlevel 1 (
        echo [LOI] Giai ma that bai. Kiem tra lai mat khau va thu lai.
        pause
        exit /b 1
    )
    echo [OK] Da khoi phuc khoa ky vao "%USERPROFILE%\.vnkey-signing".
)

:: Kiểm tra khóa ký khớp với mã nguồn trước khi làm bất kỳ việc gì
%PY_CMD% scripts\sign-release.py --check-key
if errorlevel 1 (
    pause
    exit /b 1
)

:: Lấy mô tả thay đổi từ tham số dòng lệnh hoặc hỏi nhanh 1 dòng
set "MSG=%*"
if not defined MSG (
    echo.
    set /p "MSG=Mo ta thay doi (Enter = Cap nhat dinh ky): "
)
if not defined MSG set "MSG=Cap nhat dinh ky"

echo.
echo ==> Dong bo nhanh main moi nhat...
git switch main && git pull --ff-only
if errorlevel 1 (
    echo [LOI] Khong the cap nhat nhanh main. Kiem tra git status.
    pause
    exit /b 1
)

echo.
echo ==> Bat dau phat hanh EnVi (build, kiem chung, day tag, doi CI 3 he va tu ky)...
%PY_CMD% scripts\release.py patch "!MSG!"
set "EXIT_CODE=%ERRORLEVEL%"

echo.
if "%EXIT_CODE%"=="0" (
    echo ==============================================================
    echo   HOAN TAT! Ban cap nhat EnVi da len song du 3 HDH & Website.
    echo ==============================================================
) else (
    echo ==============================================================
    echo   CO LOI (ma %EXIT_CODE%). Xem dong bao loi phia tren.
    echo ==============================================================
)
pause
exit /b %EXIT_CODE%
