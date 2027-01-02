# Mide la memoria que ocupan Leaf y Microsoft Word con los mismos documentos.
# Solo abre copias de los documentos de esta carpeta. No lee ningún otro documento, no envía nada
# y no apunta nombres, cuentas ni carpetas: el resultado es un archivo de texto que se puede leer.
param([int]$Rondas = 3, [int]$Documentos = 99, [string]$RutaLeaf, [string]$RutaWord, [string]$Salida, [switch]$SinPausa)
$ErrorActionPreference = 'Stop'
$aqui = Split-Path -Parent $MyInvocation.MyCommand.Path
if (!$Salida) { $Salida = Split-Path -Parent $aqui }
$trabajo = Join-Path ([IO.Path]::GetTempPath()) 'prueba-leaf-word'
$avisos = New-Object Collections.ArrayList

Add-Type -TypeDefinition @'
using System; using System.ComponentModel; using System.Runtime.InteropServices;
public static class Equipo {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
  struct Info {
    public int size; public uint mask; public IntPtr window; public string verb, file, parameters, directory;
    public int show; public IntPtr instance, list; public string type; public IntPtr key; public uint hotkey;
    public IntPtr icon, process;
  }
  [DllImport("shell32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool ShellExecuteExW(ref Info info);
  [DllImport("kernel32.dll")] static extern uint SetThreadExecutionState(uint state);
  [DllImport("user32.dll")] static extern bool ShowWindowAsync(IntPtr window, int show);
  public static void Minimizar(IntPtr window) { ShowWindowAsync(window, 6); }
  // Lo mismo que elegir el programa en «Abrir con».
  public static void AbrirCon(string type, string path) {
    Info info = new Info { mask = 1, verb = "open", file = path, type = type, show = 1 };
    info.size = Marshal.SizeOf(info);
    if (!ShellExecuteExW(ref info)) throw new Win32Exception();
  }
  // Que la pantalla y el equipo no se apaguen durante la prueba.
  public static void Despierto(bool si) { SetThreadExecutionState(si ? 0x80000003u : 0x80000000u); }
}
'@

function Buscar-Leaf {
    if ($RutaLeaf) { return @{ nombre = 'Leaf'; exe = $RutaLeaf; raiz = (Split-Path -Parent (Split-Path -Parent $RutaLeaf)); tipo = $null; version = '?'; origen = 'otra copia' } }
    $paquete = Get-AppxPackage -Name 'davidprieto.LeafDocuments' -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($paquete) {
        $app = "$($paquete.PackageFamilyName)!Leaf"
        $tipo = (Get-Item 'HKCU:\Software\Classes\.docx\OpenWithProgids' -ErrorAction SilentlyContinue).Property | Where-Object {
            (Get-ItemProperty "HKCU:\Software\Classes\$_\Application" -ErrorAction SilentlyContinue).AppUserModelID -eq $app } | Select-Object -First 1
        # 1.0.10041.0 es la 0.1.0-beta.4, primer paquete para Windows
        $version = "$($paquete.Version)"
        if ($version -match '^1\.0\.([12])(\d{3})\d\.0$') { $version = '0.1.0-' + @{ '1' = 'beta'; '2' = 'rc' }[$Matches[1]] + '.' + [int]$Matches[2] + " ($version)" }
        if ($tipo) { return @{ nombre = 'Leaf'; exe = $null; raiz = $paquete.InstallLocation; tipo = $tipo; version = $version; origen = 'Microsoft Store' } }
    }
    $exe = Join-Path $env:LOCALAPPDATA 'Programs\Leaf\bin\leaf.exe'
    if (Test-Path $exe) { return @{ nombre = 'Leaf'; exe = $exe; raiz = (Split-Path -Parent (Split-Path -Parent $exe)); tipo = $null; version = '?'; origen = 'instalador' } }
}
function Buscar-Word {
    $exe = $RutaWord
    foreach ($raiz in 'HKCU:', 'HKLM:') {
        if (!$exe) { $exe = (Get-ItemProperty "$raiz\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\Winword.exe" -ErrorAction SilentlyContinue).'(default)' }
    }
    if ($exe) { $exe = $exe.Trim('"') }
    if (!$exe -or !(Test-Path $exe)) {
        $exe = Get-Item 'C:\Program Files*\Microsoft Office\root\Office*\WINWORD.EXE', 'C:\Program Files*\Microsoft Office\Office*\WINWORD.EXE' -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
    }
    if ($exe -and (Test-Path $exe)) { return @{ nombre = 'Word'; exe = $exe; raiz = $null; tipo = $null; version = (Get-Item $exe).VersionInfo.ProductVersion; origen = '' } }
}
function Proceso($app) { if ($app.nombre -eq 'Leaf') { 'leaf' } else { [IO.Path]::GetFileNameWithoutExtension($app.exe) } }
function Ventanas($app) { @(Get-Process (Proceso $app) -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 }) }

# Nunca se cierra a la fuerza un programa: puede tener trabajo sin guardar.
function Esperar-Cerrado($app, [string]$mensaje) {
    $dicho = $false; $fin = (Get-Date).AddSeconds(8)
    while ((Ventanas $app).Count) {
        if (!$dicho -and (Get-Date) -gt $fin) { Write-Host "`n  $mensaje" -ForegroundColor Yellow; $dicho = $true; [Console]::Beep() }
        Start-Sleep -Milliseconds 500
    }
    $fin = (Get-Date).AddSeconds(10)      # Office puede dejar Word preparado en segundo plano, sin ventana
    while ((Get-Process (Proceso $app) -ErrorAction SilentlyContinue) -and (Get-Date) -lt $fin) { Start-Sleep -Milliseconds 500 }
    Start-Sleep 1
}
function Procesos($app) {
    $todos = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name, ExecutablePath, CreationDate)
    $nombre = (Proceso $app) + '.exe'
    $suyos = @($todos | Where-Object { $_.Name -eq $nombre -or ($app.raiz -and $_.ExecutablePath -and $_.ExecutablePath.StartsWith($app.raiz, 'OrdinalIgnoreCase')) })
    do {        # y los que hayan abierto ellos
        $antes = $suyos.Count; $ids = @{}; $suyos | ForEach-Object { $ids[$_.ProcessId] = $_.CreationDate }
        $suyos += @($todos | Where-Object { !$ids.ContainsKey($_.ProcessId) -and $ids.ContainsKey($_.ParentProcessId) -and $_.CreationDate -ge $ids[$_.ParentProcessId] })
    } while ($suyos.Count -gt $antes)
    $suyos
}
function Procesador($lista) {
    $s = 0.0
    foreach ($p in $lista) { $x = Get-Process -Id $p.ProcessId -ErrorAction SilentlyContinue; if ($x -and $x.TotalProcessorTime) { $s += $x.TotalProcessorTime.TotalSeconds } }
    $s
}
function Esperar-Calma($app) {
    $fin = (Get-Date).AddSeconds(60); $minimo = (Get-Date).AddSeconds(6); $quieto = 0; $antes = Procesador (Procesos $app)
    while ((Get-Date) -lt $fin -and ($quieto -lt 3 -or (Get-Date) -lt $minimo)) {
        $t = Get-Date; Start-Sleep 1
        $ahora = Procesador (Procesos $app); $uso = ($ahora - $antes) / ((Get-Date) - $t).TotalSeconds; $antes = $ahora
        if ($uso -ge 0 -and $uso -lt 0.08) { $quieto++ } else { $quieto = 0 }
    }
}
function Memoria($app) {
    $lista = @(Procesos $app); $privada = 0.0; $reservada = 0.0; $tarjeta = 0.0
    $datos = @{}; Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate, PrivateBytes | ForEach-Object { $datos[[uint32]$_.IDProcess] = $_ }
    foreach ($p in $lista) { $x = $datos[[uint32]$p.ProcessId]; if ($x) { $privada += $x.WorkingSetPrivate; $reservada += $x.PrivateBytes } }
    $gpu = @(Get-CimInstance Win32_PerfRawData_GPUPerformanceCounters_GPUProcessMemory -ErrorAction SilentlyContinue)
    foreach ($g in $gpu) { if ($g.Name -match '^pid_(\d+)_' -and @($lista.ProcessId) -contains [uint32]$Matches[1]) { $tarjeta += $g.DedicatedUsage + $g.SharedUsage } }
    [ordered]@{ memoria = [math]::Round($privada / 1MB, 1); tarjeta = [math]::Round($tarjeta / 1MB, 1); reservada = [math]::Round($reservada / 1MB, 1)
        tarjeta_medida = [bool]$gpu.Count; procesos = @($lista | ForEach-Object { $_.Name } | Sort-Object) }
}
function Cerrar($app, [string]$archivo) {
    $nombre = [IO.Path]::GetFileNameWithoutExtension($archivo); $suya = { Ventanas $app | Where-Object { $_.MainWindowTitle -like "*$nombre*" } }
    if ($app.nombre -eq 'Word') {
        try {       # dar nuestro documento por guardado, para que no pregunte. Word solo se deja hablar tras perder el foco
            & $suya | ForEach-Object { [Equipo]::Minimizar($_.MainWindowHandle) }; Start-Sleep 1
            $w = [Runtime.InteropServices.Marshal]::GetActiveObject('Word.Application')
            foreach ($d in $w.Documents) { if ($d.Name -eq [IO.Path]::GetFileName($archivo)) { $d.Saved = $true } }
            [void][Runtime.InteropServices.Marshal]::ReleaseComObject($w)
        } catch { }
        $d = $w = $null; [GC]::Collect(); [GC]::WaitForPendingFinalizers()
    }
    # Solo la ventana de nuestro documento, como al pulsar la X
    & $suya | ForEach-Object { [void]$_.CloseMainWindow() }
    Esperar-Cerrado $app "Cierra $($app.nombre), por favor. Si pregunta por el documento de la prueba, elige «No guardar». La prueba sigue sola."
}
function Medir($app, [string]$archivo) {
    Esperar-Cerrado $app "Guarda lo que tengas abierto en $($app.nombre) y ciérralo. La prueba sigue sola."
    if ($app.tipo) { [Equipo]::AbrirCon($app.tipo, $archivo) } else { Start-Process $app.exe -ArgumentList "`"$archivo`"" }
    $nombre = [IO.Path]::GetFileNameWithoutExtension($archivo); $fin = (Get-Date).AddSeconds(60); $r = $null
    while (!($v = @(Ventanas $app | Where-Object { $_.MainWindowTitle -like "*$nombre*" })) -and (Get-Date) -lt $fin) { Start-Sleep -Milliseconds 250 }
    if ($v) {
        Esperar-Calma $app; $r = Memoria $app
        if (!(Ventanas $app | Where-Object { $_.MainWindowTitle -like "*$nombre*" }) -or !$r.memoria) { $r = $null }
    }
    Cerrar $app $archivo
    $r
}
function Mediana($v) { $v = @($v | Sort-Object); $n = $v.Count; if (!$n) { return $null }; if ($n % 2) { $v[($n - 1) / 2] } else { ($v[$n / 2 - 1] + $v[$n / 2]) / 2 } }
function Terminar([string]$texto, [int]$codigo) { [Equipo]::Despierto($false); Write-Host "`n$texto"; if (!$SinPausa) { [void](Read-Host "`nPulsa Intro para cerrar esta ventana") }; exit $codigo }

try {
    Write-Host "Prueba de memoria de Leaf y Word`n" -ForegroundColor Cyan
    $leaf = Buscar-Leaf; $word = Buscar-Word
    if (!$leaf) { Terminar 'No encuentro Leaf. Instálala desde la Microsoft Store (https://apps.microsoft.com/detail/9nkrb194fr16), ábrela una vez y vuelve a empezar.' 2 }
    if (!$word) { Terminar 'No encuentro Microsoft Word en este equipo. Hace falta el programa; Word en el navegador no sirve.' 2 }
    if ($leaf.version -eq '?') { try { $leaf.version = (Get-Content (Join-Path $leaf.raiz 'BUILD.json') -Raw | ConvertFrom-Json).version } catch { } }
    $apps = @($leaf, $word)
    $docs = @(Get-ChildItem (Join-Path $aqui 'documentos') -Filter *.docx | Sort-Object Name | Select-Object -First $Documentos)
    if (!$docs) { Terminar 'Faltan los documentos de la prueba. Extrae todo el archivo .zip antes de empezar.' 2 }
    Write-Host "Leaf $($leaf.version) y Word $($word.version); $($docs.Count) documentos, $Rondas veces cada uno."
    Write-Host "Tardará unos $([math]::Ceiling($docs.Count * $Rondas * 2 * 17 / 60)) minutos. Se abrirán y cerrarán ventanas solas: no uses el equipo mientras tanto."
    Write-Host 'Para dejarlo, cierra esta ventana.'
    [Equipo]::Despierto($true)
    if (Test-Path $trabajo) { Remove-Item $trabajo -Recurse -Force }
    [void](New-Item $trabajo -ItemType Directory)
    # Copias hechas byte a byte: sin la marca de «descargado de Internet», que abriría Word en vista protegida.
    foreach ($d in $docs) { [IO.File]::WriteAllBytes((Join-Path $trabajo "prueba-$($d.Name)"), [IO.File]::ReadAllBytes($d.FullName)) }
    Write-Host "`nAbro cada programa una vez antes de medir..."
    foreach ($a in $apps) { if (!(Medir $a (Join-Path $trabajo "prueba-$($docs[0].Name)"))) { [void]$avisos.Add("$($a.nombre): no se vio el primer documento en el calentamiento") } }
    $medidas = [ordered]@{}; foreach ($d in $docs) { $medidas[$d.Name] = @{ Leaf = @(); Word = @() } }
    for ($i = 0; $i -lt $Rondas; $i++) {
        foreach ($d in $docs) {
            foreach ($a in $(if ($i % 2) { $word, $leaf } else { $leaf, $word })) {
                $r = $null
                try { $r = Medir $a (Join-Path $trabajo "prueba-$($d.Name)") } catch { [void]$avisos.Add("$($a.nombre), $($d.Name): error $($_.Exception.GetType().Name)") }
                if ($r) { $medidas[$d.Name][$a.nombre] += , $r; Write-Host ("  {0}/{1}  {2,-28} {3}: {4:N0} MB" -f ($i + 1), $Rondas, $d.Name, $a.nombre, $r.memoria) }
                else { [void]$avisos.Add("$($a.nombre), $($d.Name): sin medida"); Write-Host "  $($i + 1)/$Rondas  $($d.Name)  $($a.nombre): sin medida" -ForegroundColor Yellow }
            }
        }
    }
    $filas = @(); $suma = @{ Leaf = @(); Word = @(); LeafT = @(); WordT = @() }
    foreach ($d in $docs) {
        $m = @{}; foreach ($n in 'Leaf', 'Word') { $m[$n] = Mediana @($medidas[$d.Name][$n] | ForEach-Object { $_.memoria }); $m[$n + 'T'] = Mediana @($medidas[$d.Name][$n] | ForEach-Object { $_.tarjeta }) }
        $filas += '{0,-28}{1,8:N0}{2,8:N0}{3,12:N0}{4,8:N0}' -f $d.Name, $m.Leaf, $m.Word, $m.LeafT, $m.WordT
        if ($m.Leaf -and $m.Word) { foreach ($k in @($suma.Keys)) { $suma[$k] += $m[$k] } }
    }
    $media = { param($v) if ($v.Count) { ($v | Measure-Object -Average).Average } }
    $filas += '{0,-28}{1,8:N0}{2,8:N0}{3,12:N0}{4,8:N0}' -f 'MEDIA', (& $media $suma.Leaf), (& $media $suma.Word), (& $media $suma.LeafT), (& $media $suma.WordT)
    $so = Get-CimInstance Win32_OperatingSystem; $pc = Get-CimInstance Win32_ComputerSystem
    $equipo = [ordered]@{ windows = "$($so.Caption) $($so.Version)"; procesador = "$(@(Get-CimInstance Win32_Processor)[0].Name)".Trim(); memoria_gb = [math]::Round($pc.TotalPhysicalMemory / 1GB); tarjetas = @(Get-CimInstance Win32_VideoController | ForEach-Object { $_.Name }) }
    $json = [ordered]@{ formato = 1; equipo = $equipo; leaf = "$($leaf.version), $($leaf.origen)"; word = $word.version; rondas = $Rondas; avisos = @($avisos)
        documentos = @($docs | ForEach-Object { [ordered]@{ nombre = $_.Name; leaf = @($medidas[$_.Name].Leaf); word = @($medidas[$_.Name].Word) } }) } | ConvertTo-Json -Depth 8 -Compress
    $texto = @("Memoria de Leaf y Word con los mismos documentos, en MB (mediana de $Rondas veces)", '', ('{0,-28}{1,16}{2,20}' -f '', 'Memoria', 'Tarjeta gráfica'), ('{0,-28}{1,8}{2,8}{3,12}{4,8}' -f 'Documento', 'Leaf', 'Word', 'Leaf', 'Word')) + $filas + @('',
        '«Memoria» es la misma que enseña el Administrador de tareas, sumando todos los procesos de cada programa.',
        "Leaf $($leaf.version) ($($leaf.origen)); Word $($word.version)", "$($equipo.windows); $($equipo.procesador); $($equipo.memoria_gb) GB; $($equipo.tarjetas -join ', ')") + @($avisos) + @('', 'Datos completos:', $json)
    $archivo = Join-Path $Salida 'RESULTADO.txt'
    try { [IO.File]::WriteAllLines($archivo, [string[]]$texto, (New-Object Text.UTF8Encoding $true)) }
    catch { $archivo = Join-Path ([Environment]::GetFolderPath('Desktop')) 'RESULTADO.txt'; [IO.File]::WriteAllLines($archivo, [string[]]$texto, (New-Object Text.UTF8Encoding $true)) }
    Write-Host ''; $filas | ForEach-Object { Write-Host $_ }
    Remove-Item $trabajo -Recurse -Force -ErrorAction SilentlyContinue
    if (!$SinPausa) { Start-Process explorer.exe "/select,`"$archivo`"" }
    Terminar 'Terminado. Manda el archivo RESULTADO.txt, que está en la carpeta que se acaba de abrir. Gracias.' 0
} catch {
    Terminar "La prueba se ha parado: $($_.Exception.Message) (línea $($_.InvocationInfo.ScriptLineNumber)). Manda una foto de esta ventana, por favor." 1
}
