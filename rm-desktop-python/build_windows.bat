@echo off
chcp 65001 >nul
title RmDesktop - Сборка Windows exe
echo ========================================
echo   RmDesktop - Сборка Windows Portable
echo ========================================
echo.

REM Проверка Python
python --version >nul 2>&1
if errorlevel 1 (
    python3 --version >nul 2>&1
    if errorlevel 1 (
        echo [ОШИБКА] Python не найден. Установите с https://python.org
        pause
        exit /b 1
    )
    set PYTHON=python3
) else (
    set PYTHON=python
)

%PYTHON% --version
echo.

REM Установка зависимостей
echo [1/3] Установка зависимостей...
%PYTHON% -m pip install mss pynput pyperclip websockets pillow pyinstaller --quiet
if errorlevel 1 (
    echo [ОШИБКА] Установка зависимостей не удалась
    pause
    exit /b 1
)
echo [OK] Зависимости установлены
echo.

REM Сборка
echo [2/3] Сборка exe файла...
%PYTHON% build_exe.py
if errorlevel 1 (
    echo [ОШИБКА] Сборка не удалась
    pause
    exit /b 1
)

echo.
echo [3/3] Готово!
echo ========================================
echo   exe файл: dist\RmDesktop.exe
echo ========================================
echo.
pause
