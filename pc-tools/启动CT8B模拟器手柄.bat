@echo off
chcp 65001 >nul
title HotRC CT-8B USB Simulator Bridge
cd /d "%~dp0"
python -c "import serial" 2>nul
if errorlevel 1 (
    echo Installing pyserial...
    pip install pyserial
)
python ct8b_vjoy.py
pause
