; Windows gorev cubugu (src/dock): Zodyvel cubugu gizlemisse, uygulama kapatilmadan once geri getirilir.
; Isaret dosyasi yoksa hicbir sey calismaz. Kurulum yeni exe'yi gecici klasorden calistirir: kurulu eski surum bu
; argumani bilmeyebilir. Ad, ASCII disi harfleri kacisla yazar; dosya kodlamasindan etkilenmez.
!define ZODY_BAR_MARKER "$LOCALAPPDATA\Zodyvel\taskbar-hidden.txt"
!define ZODY_BAR_LINK "$SMPROGRAMS\G${U+00F6}rev ${U+00E7}ubu${U+011F}unu geri getir.lnk"

!macro NSIS_HOOK_PREINSTALL
  ${If} ${FileExists} "${ZODY_BAR_MARKER}"
    InitPluginsDir
    File "/oname=$PLUGINSDIR\zodyvel-cubuk.exe" "${MAINBINARYSRCPATH}"
    ExecWait '"$PLUGINSDIR\zodyvel-cubuk.exe" --taskbar-restore'
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ${If} ${FileExists} "${ZODY_BAR_MARKER}"
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --taskbar-restore'
  ${EndIf}
!macroend

; Kaldırılınca Zodyvel'in "Windows ile başlat" kaydı da silinir (uygulama kendisi yazar, kurulum değil).
!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Zodyvel"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "Zodyvel"
  ${If} $UpdateMode <> 1
    Delete "${ZODY_BAR_LINK}"
    ; Bekci, uygulama kapaninca bir iki saniyede kendiliginden cikar.
    Sleep 2000
    Delete "$LOCALAPPDATA\Zodyvel\bekci\zodyvel-bekci.exe*"
    RMDir "$LOCALAPPDATA\Zodyvel\bekci"
    RMDir "$INSTDIR"
  ${EndIf}
!macroend

; Ses bu sürümde yok (ses-beklemede dalı): eski kurulumdan kalan ses yardımcısı silinir.
!macro NSIS_HOOK_POSTINSTALL
  Delete "$INSTDIR\zodyvel-voice.exe"
  CreateShortcut "${ZODY_BAR_LINK}" "$INSTDIR\${MAINBINARYNAME}.exe" "--taskbar-restore"
!macroend
