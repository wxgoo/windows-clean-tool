@echo off
chcp 65001 >nul
title 打包 Windows 清理工具（Rust 原生版）
cd /d "%~dp0"

echo ============================================
echo   Windows 清理工具 - Rust 原生版打包
echo ============================================
echo.

where cargo >nul 2>nul
if errorlevel 1 (
    echo [提示] cargo 不在 PATH，尝试添加用户目录...
    set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
)

echo [1/3] 编译 Release 版本...
cd rust
cargo build --release
if errorlevel 1 (
    echo [错误] 编译失败！
    cd ..
    pause
    exit /b 1
)
cd ..

echo [2/3] 复制 exe 到 dist...
if not exist dist mkdir dist
copy /Y "rust\target\release\Windows清理工具.exe" "dist\Windows清理工具.exe" >nul

echo [3/3] 自检...
rem 程序为 Windows 子系统，start /wait 确保批处理等待自检输出结束
start /wait "" "dist\Windows清理工具.exe" -SelfTest

echo.
echo ============================================
echo   完成！产物：dist\Windows清理工具.exe
echo   单文件原生 exe，无 Python/PowerShell 脚本依赖
echo ============================================
pause
