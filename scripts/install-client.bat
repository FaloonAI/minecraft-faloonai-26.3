@echo off
if exist "%~dp0install-client.ps1" (
  powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install-client.ps1" %*
) else (
  powershell -NoProfile -ExecutionPolicy Bypass -Command "[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12; $s = Invoke-RestMethod 'https://raw.githubusercontent.com/FaloonAI/minecraft-faloonai-26.3/main/scripts/install-client.ps1'; & ([scriptblock]::Create($s.TrimStart([char]0xFEFF)))"
)
set "EXIT_CODE=%ERRORLEVEL%"
pause
exit /b %EXIT_CODE%
