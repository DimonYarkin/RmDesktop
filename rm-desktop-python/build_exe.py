"""
Скрипт сборки RmDesktop в Windows exe через PyInstaller.
Запуск: python build_exe.py
"""
import subprocess
import sys
import os


def build():
    print("=" * 50)
    print("  Сборка RmDesktop в Windows exe")
    print("=" * 50)

    # Проверка PyInstaller
    try:
        import PyInstaller
        print(f"[OK] PyInstaller {PyInstaller.__version__}")
    except ImportError:
        print("[...] Установка PyInstaller...")
        subprocess.check_call([sys.executable, "-m", "pip", "install", "pyinstaller"])

    # Параметры сборки
    args = [
        sys.executable, "-m", "PyInstaller",
        "--onefile",                    # Один файл exe
        "--windowed",                   # Без консольного окна
        "--name=RmDesktop",             # Имя exe
        "--icon=NONE",                  # Иконка (можно заменить на .ico файл)
        "--add-data=protocol.py;.",     # Включаем protocol.py
        # Скрытые импорты
        "--hidden-import=mss",
        "--hidden-import=mss.tools",
        "--hidden-import=pynput",
        "--hidden-import=pynput.mouse",
        "--hidden-import=pynput.keyboard",
        "--hidden-import=pyperclip",
        "--hidden-import=websockets",
        "--hidden-import=PIL",
        "--hidden-import=PIL.Image",
        # Оптимизация
        "--strip",
        "--clean",
        # Точка входа
        "app.py",
    ]

    print("\n[Сборка] Запуск PyInstaller...")
    print(f"[Сборка] Команда: {' '.join(args)}")

    result = subprocess.run(args, cwd=os.path.dirname(os.path.abspath(__file__)))

    if result.returncode == 0:
        exe_path = os.path.join("dist", "RmDesktop.exe")
        if os.path.exists(exe_path):
            size_mb = os.path.getsize(exe_path) / (1024 * 1024)
            print(f"\n[Готово!] exe файл: {exe_path}")
            print(f"[Готово!] Размер: {size_mb:.1f} MB")
        else:
            print("\n[ОШИБКА] exe файл не найден в папке dist/")
    else:
        print(f"\n[ОШИБКА] Код возврата: {result.returncode}")


if __name__ == "__main__":
    build()
