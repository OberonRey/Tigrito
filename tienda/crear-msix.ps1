# Crea el paquete MSIX para la Microsoft Store (sin firmar: la tienda lo firma).
#
#   pwsh tienda/crear-msix.ps1 -Exe target\release\tigrito.exe -Version 1.2.3 -Salida dist
#
# La identidad la da el Partner Center (Producto → Identidad del producto). Se
# toma de las variables de entorno MSIX_NOMBRE, MSIX_EDITOR y MSIX_EDITOR_NOMBRE;
# sin ellas se usan valores de prueba, que sirven para comprobar el paquete
# pero no para subirlo a la tienda.
param(
  [Parameter(Mandatory)] [string] $Exe,
  [Parameter(Mandatory)] [string] $Version,
  [string] $Salida = "dist"
)
$ErrorActionPreference = "Stop"

$nombre = if ($env:MSIX_NOMBRE) { $env:MSIX_NOMBRE } else { "Tigrito.Prueba" }
$editor = if ($env:MSIX_EDITOR) { $env:MSIX_EDITOR } else { "CN=Tigrito Prueba" }
$editorNombre = if ($env:MSIX_EDITOR_NOMBRE) { $env:MSIX_EDITOR_NOMBRE } else { "Nicolas Matias Fuentes Hernandez" }

# La tienda exige cuatro números y el último en 0: 1.2.3 → 1.2.3.0
$numeros = ($Version -split '[.-]')[0..2] | ForEach-Object { [int]$_ }
$version4 = "$($numeros -join '.').0"

$raiz = Split-Path -Parent $PSScriptRoot
$tmp = Join-Path ([IO.Path]::GetTempPath()) "tigrito-msix"
if (Test-Path $tmp) { Remove-Item -Recurse -Force $tmp }
New-Item -ItemType Directory -Force "$tmp\assets" | Out-Null
Copy-Item $Exe "$tmp\tigrito.exe"
Copy-Item "$PSScriptRoot\assets\*.png" "$tmp\assets\"
$manifiesto = Get-Content -Raw -Encoding utf8 "$PSScriptRoot\AppxManifest.xml"
$manifiesto = $manifiesto.Replace("{NOMBRE}", [Security.SecurityElement]::Escape($nombre)).
  Replace("{EDITOR}", [Security.SecurityElement]::Escape($editor)).
  Replace("{EDITOR_NOMBRE}", [Security.SecurityElement]::Escape($editorNombre)).
  Replace("{VERSION}", $version4)
[IO.File]::WriteAllText("$tmp\AppxManifest.xml", $manifiesto, (New-Object Text.UTF8Encoding $false))

$makeappx = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makeappx.exe" |
  Sort-Object FullName -Descending | Select-Object -First 1
if (-not $makeappx) { throw "No se encontró makeappx.exe (Windows SDK)" }
New-Item -ItemType Directory -Force $Salida | Out-Null
$msix = Join-Path (Resolve-Path $Salida) "tigrito-$Version.msix"
& $makeappx.FullName pack /o /d $tmp /p $msix
if ($LASTEXITCODE -ne 0) { throw "makeappx falló" }
Write-Host "Paquete: $msix ($nombre, $version4)"
