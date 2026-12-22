# Zodyvel-ac.cmd bunu çalıştırır: açık Zodyvel'i kapatır, hazır derlenmiş Zodyvel-son.exe'yi yerine koyar ve açar.
# Derlemez; pnpm, node ya da cargo istemez. Windows görev çubuğu görünmüyorsa yeni sürümü açmaz.
# -SadeceBak: hiçbir şeyi değiştirmez, yalnız durumu yazar.
param([switch]$SadeceBak)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$new = Join-Path $root 'Zodyvel-son.exe'
$newHook = Join-Path $root 'Zodyvel-son-hook.exe'
$exe = Join-Path $root 'Zodyvel.exe'
$old = Join-Path $root 'Zodyvel-onceki.exe'

Add-Type -Namespace Zv -Name Win -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr FindWindowW(string c, string t);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(System.IntPtr h);
'@

function Test-Bar {
  $bar = [Zv.Win]::FindWindowW('Shell_TrayWnd', $null)
  return ($bar -ne [IntPtr]::Zero) -and [Zv.Win]::IsWindowVisible($bar)
}
function Get-Zody { return @(Get-Process -Name 'Zodyvel' -ErrorAction SilentlyContinue) }
function Wait-Until([scriptblock]$Check, [int]$Seconds) {
  $end = (Get-Date).AddSeconds($Seconds)
  while (-not (& $Check)) {
    if ((Get-Date) -gt $end) { return $false }
    Start-Sleep -Milliseconds 300
  }
  return $true
}
function Restore-Bar {
  $p = Start-Process -FilePath $new -ArgumentList '--taskbar-restore' -PassThru
  if (-not $p.WaitForExit(30000)) { try { $p.Kill() } catch {} }
}
function Get-Sum([string]$Path) { return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash }

try {
  if (-not (Test-Path -LiteralPath $new)) { throw "Yeni sürüm bulunamadı: $new" }
  if ($SadeceBak) {
    Write-Host "Yeni sürüm: $new"
    Write-Host "Açık Zodyvel sayısı: $((Get-Zody).Count)"
    Write-Host "Görev çubuğu görünüyor: $(Test-Bar)"
    Write-Host "Zaten yeni sürüm: $((Test-Path -LiteralPath $exe) -and (Get-Sum $exe) -eq (Get-Sum $new))"
    exit 0
  }

  if ((Get-Zody).Count -gt 0) {
    Write-Host 'Görev çubuğu geri getiriliyor...'
    Restore-Bar
    Write-Host 'Eski Zodyvel kapatılıyor...'
    # Önce nazikçe, kapanmazsa zorla. (Get-Process ile alınan süreçler; başka program kapatılmaz.)
    Get-Zody | ForEach-Object { [void]$_.CloseMainWindow() }
    if (-not (Wait-Until { (Get-Zody).Count -eq 0 } 5)) {
      Get-Zody | Stop-Process -Force -ErrorAction SilentlyContinue
      if (-not (Wait-Until { (Get-Zody).Count -eq 0 } 5)) { throw 'Eski Zodyvel kapatılamadı. Tepsideki simgesinden Çıkış yapıp yeniden dene.' }
    }
  }

  Restore-Bar
  if (-not (Wait-Until { Test-Bar } 10)) {
    throw "Windows görev çubuğu gelmedi, yeni sürüm açılmadı. Ctrl+Shift+Esc ile Görev Yöneticisi'ni aç, 'Windows Gezgini'ne sağ tıkla, 'Yeniden başlat'ı seç, sonra bu dosyaya yeniden çift tıkla."
  }
  Write-Host 'Görev çubuğu yerinde.'

  Write-Host 'Yeni sürüm yerine konuyor...'
  if (-not (Test-Path -LiteralPath $exe) -or (Get-Sum $exe) -ne (Get-Sum $new)) {
    $done = $false
    for ($i = 0; $i -lt 10 -and -not $done; $i++) {
      # Kapanan sürecin dosyası bir an kilitli kalabilir.
      try {
        if ((Test-Path -LiteralPath $exe) -and $i -eq 0) { Copy-Item -LiteralPath $exe -Destination $old -Force }
        Copy-Item -LiteralPath $new -Destination $exe -Force
        $done = $true
      } catch { Start-Sleep -Milliseconds 500 }
    }
    if (-not $done -or (Get-Sum $exe) -ne (Get-Sum $new)) { throw 'Yeni sürüm kopyalanamadı. Birkaç saniye sonra yeniden dene.' }
  }
  if (Test-Path -LiteralPath $newHook) {
    try { Copy-Item -LiteralPath $newHook -Destination (Join-Path $root 'zodyvel-hook.exe') -Force } catch { Write-Host 'Not: zodyvel-hook.exe kullanımda, eskisi kaldı.' }
  }

  Write-Host 'Zodyvel açılıyor...'
  Start-Process -FilePath $exe -WorkingDirectory $root
  Start-Sleep -Seconds 4
  if ((Get-Zody).Count -eq 0) { throw 'Zodyvel açıldı ama hemen kapandı.' }
  Write-Host 'Tamam: yeni Zodyvel açık.' -ForegroundColor Green
  Start-Sleep -Seconds 4
} catch {
  Write-Host ''
  Write-Host "Olmadı: $($_.Exception.Message)" -ForegroundColor Red
  [void](Read-Host 'Kapatmak için Enter')
  exit 1
}
