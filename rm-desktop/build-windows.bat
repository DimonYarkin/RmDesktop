@echo off
chcp 65001 >nul
echo ========================================
echo   RmDesktop - Сборка Windows Portable
echo ========================================
echo.

REM Проверка Node.js
node --version >nul 2>&1
if errorlevel 1 (
    echo [ОШИБКА] Node.js не найден. Установите с https://nodejs.org
    pause
    exit /b 1
)

REM Проверка Rust
cargo --version >nul 2>&1
if errorlevel 1 (
    echo [ОШИБКА] Rust не найден. Установите с https://rustup.rs
    pause
    exit /b 1
)

REM Установка зависимостей
echo [1/3] Установка зависимостей...
call npm install --legacy-peer-deps
if errorlevel 1 (
    echo [ОШИБКА] npm install не удался
    pause
    exit /b 1
)

REM Сборка
echo.
echo [2/3] Сборка приложения...
call npx tauri build
if errorlevel 1 (
    echo [ОШИБКА] Сборка не удалась
    pause
    exit /b 1
)

echo.
echo [3/3] Готово!
echo.
echo ========================================
echo   Portable exe: src-tauri\target\release\bundle\nsis\
echo   Установщик:   src-tauri\target\release\bundle\nsis\
echo ========================================
echo.
pause
