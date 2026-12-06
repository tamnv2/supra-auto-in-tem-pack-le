@echo off
setlocal
set "SUPRA_EXE=%~dp0ho-tro-nghiep-vu-hang-chan.exe"
if not exist "%SUPRA_EXE%" (
  echo Missing ho-tro-nghiep-vu-hang-chan.exe. Extract the ZIP first.
  exit /b 1
)
powershell.exe -NoProfile -Command "$p=$env:SUPRA_EXE; $w=New-Object -ComObject WScript.Shell; $name='Ho tro nghiep vu hang chan.lnk'; $l=$w.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Desktop')) $name)); $l.TargetPath=$p; $l.WorkingDirectory=[IO.Path]::GetDirectoryName($p); $l.IconLocation=$p+',0'; $l.Description='Ho tro nghiep vu hang chan'; $l.Save()"
exit /b %errorlevel%
