@echo off
setlocal
set "APP=%~dp0WmsPackingAssistant.exe"
if not exist "%APP%" (
  echo Khong tim thay WmsPackingAssistant.exe trong thu muc hien tai.
  pause
  exit /b 1
)
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "$exe=$env:APP; $desk=[Environment]::GetFolderPath('Desktop'); if(!(Test-Path $desk)) { throw 'DESKTOP_NOT_FOUND' }; $w=New-Object -ComObject WScript.Shell; $name=(-join (72,7895,32,116,114,7907,32,105,110,32,116,101,109,32,99,104,7861,110,32,38,32,108,7867 | ForEach-Object { [char]$_ })); $s=$w.CreateShortcut((Join-Path $desk ($name+'.lnk'))); $s.TargetPath=$exe; $s.WorkingDirectory=[System.IO.Path]::GetDirectoryName($exe); $s.IconLocation=$exe+',0'; $s.Description=$name; $s.Save()"
if errorlevel 1 (
  echo Tao shortcut Desktop that bai.
  pause
  exit /b 1
)
echo Da tao shortcut tren Desktop voi icon cua EXE.
pause
