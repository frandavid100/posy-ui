@echo off
title Prueba de memoria de Leaf y Word
if not exist "%~dp0archivos\prueba.ps1" (
  echo Primero extrae todo el archivo .zip: clic derecho, Extraer todo.
  echo Despues abre "Empezar la prueba" en la carpeta nueva.
  pause
  exit /b 2
)
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0archivos\prueba.ps1" %*
