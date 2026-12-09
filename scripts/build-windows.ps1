# Compila el instalador NSIS de Windows.
# Uso: .\scripts\build-windows.ps1
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

# Prioridad baja para poder seguir usando la PC; npm, cargo y rustc la heredan.
$self = Get-Process -Id $PID
$before = $self.PriorityClass
$self.PriorityClass = 'BelowNormal'
try {
    # Sin la clave del actualizador se compila igual, solo sin los archivos firmados para él.
    $extra = @()
    if (-not $env:TAURI_SIGNING_PRIVATE_KEY) {
        $extra = '--config', (Resolve-Path scripts/no-updater.conf.json).Path
    }
    npm ci
    if ($LASTEXITCODE) { throw 'npm ci falló' }
    # Directo a la CLI: con `npm run ... --` PowerShell se come el `--` y npm se queda con --config.
    & .\node_modules\.bin\tauri.cmd build @extra
    if ($LASTEXITCODE) { throw 'tauri build falló' }
    Write-Host 'Listo: src-tauri\target\release\bundle\nsis'
}
finally {
    $self.PriorityClass = $before
}
