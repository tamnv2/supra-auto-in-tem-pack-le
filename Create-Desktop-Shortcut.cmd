@echo off
setlocal
set "SUPRA_EXE=%~dp0supra-even-agent.exe"
if not exist "%SUPRA_EXE%" (
  echo Missing supra-even-agent.exe. Extract the ZIP first.
  exit /b 1
)
powershell.exe -NoProfile -Command "$p=$env:SUPRA_EXE; $w=New-Object -ComObject WScript.Shell; $name='Supra Even Agent.lnk'; $l=$w.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Desktop')) $name)); $l.TargetPath=$p; $l.WorkingDirectory=[IO.Path]::GetDirectoryName($p); $l.IconLocation=$p+',0'; $l.Description='Supra Even Agent'; $l.Save()"
exit /b %errorlevel%
