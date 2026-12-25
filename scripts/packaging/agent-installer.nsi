; The Lunaris installer for Windows: the viewer, the agent and its tray in one
; (to 0.10 the viewer had an installer of its own, "Lunaris Client").
; Built in CI from the repository root:
;   makensis /DVERSION=<x.y.z> scripts\packaging\agent-installer.nsi
; expecting the command-line agent (lunaris-agent.exe, FFmpeg and MSVC runtime
; DLLs) in .\lunaris-agent\, the approval helper (windeployqt'ed) in
; .\lunaris-approval-helper\ and the viewer (lunaris-client.exe,
; windeployqt'ed) in .\lunaris-client\. The file keeps the agent's name
; (lunaris-agent-installer-windows.exe): agents update themselves with it.
;
; The viewer opens the computers of a Lunaris server from its web page
; (lunaris:// links). Sharing this computer is a choice: on when the computer
; already shares (an upgrade), when the installer carries a join code (the
; server's "Add computer" link) and when it runs silently (the server's
; one-line install, the agent's own update); off for a computer that only
; views others. Unchosen, the agent program is there but nothing of it runs.
;
; The agent has no window: it runs as the LunarisAgentService Windows service
; (as SYSTEM in the console session, agent/src/win_service.rs), installed and
; started here, and is managed from the Lunaris server's web page. Join a
; server with the one-line installer of the server's web page, or from an
; elevated prompt:
;   $env:LUNARIS_INSTALL_TOKEN='lit_...'; & "<install folder>\lunaris-agent.exe" --system --enroll --server https://SERVER
;   Restart-Service LunarisAgentService
; The optional component "Approval helper" (lunaris-approval-helper.exe, Qt)
; lets the person at the computer accept connections made without the
; password.
;
; With /DUSBIP_SETUP=<path of usbip-win2's installer> (CI fetches it, pinned
; by its SHA-256: .github/workflows/release.yml), the optional component
; "Game mouse driver" installs usbip-win2: the agent plugs its game mouse in
; with it (agent/src/game_mouse/). Its setup also goes beside a sharing
; agent (drivers\), so the server's administrators can install it later
; from the web or the viewer.
;
; With /DVDD_DIR=<folder of the Virtual Display Driver's files: MttVDD.inf,
; MttVDD.cat, MttVDD.dll> and /DVDD_LICENSE (CI fetches them, pinned), the
; component "Virtual screen" installs that driver, turned off: a viewer
; shows it at the stream's size (agent/src/virtual_display/).

!include "MUI2.nsh"
!include "LogicLib.nsh"

!ifndef VERSION
  !define VERSION "0.0.0"
!endif

; APP names the install folder, the registry keys, the Start menu folder and
; the firewall rule, as before (upgrades find them); TITLE is what is shown.
!define APP     "Lunaris Agent"
!define TITLE   "Lunaris"
!define EXE     "lunaris-agent.exe"
!define CLIENT  "lunaris-client.exe"
!define UNINST  "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP}"
!define OLD_CLIENT_UNINST "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lunaris Client"
; usbip-win2's uninstall key (its Inno Setup AppId; agent/src/game_mouse/attach.rs).
!define USBIP_UNINST "Software\Microsoft\Windows\CurrentVersion\Uninstall\{199505b0-b93d-4521-a8c7-897818e0205a}_is1"

Name "${TITLE}"
; One LZMA stream over all files: about a third smaller than the default.
SetCompressor /SOLID lzma
OutFile "..\..\lunaris-agent-installer.exe"
InstallDir "$PROGRAMFILES64\${APP}"
InstallDirRegKey HKLM "Software\${APP}" "InstallDir"
RequestExecutionLevel admin
Unicode true

!define MUI_ABORTWARNING
!define MUI_ICON   "..\..\agent\icons\icon.ico"
!define MUI_UNICON "..\..\agent\icons\icon.ico"
; What the last page says: set in .onInit, and after joining a server.
!define MUI_FINISHPAGE_TEXT "$FinishText"

; A copy downloaded with a server's "Add computer" link (server/src/install/
; add_link.rs) carries a join code after its own data: then the agent joins
; that server at the end of the install, and the pages that ask what to
; install and where are skipped (the defaults).
Var HasCode
Var FinishText

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\..\LICENSE"
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipWithCode
!insertmacro MUI_PAGE_COMPONENTS
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipWithCode
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Vietnamese"

LangString FinishViewer ${LANG_ENGLISH} "Lunaris is installed. Open a computer from your Lunaris server's web page (Open in the Lunaris app).$\r$\n$\r$\nThis computer is not shared. To share it, run the installer from the server's $\"Add computer$\" link."
LangString FinishViewer ${LANG_VIETNAMESE} "Đã cài Lunaris. Mở một máy tính từ trang web của máy chủ Lunaris (Mở trong ứng dụng Lunaris).$\r$\n$\r$\nMáy này chưa được chia sẻ. Để chia sẻ, chạy bộ cài tải bằng link $\"Thêm máy tính$\" của máy chủ."
LangString FinishPlain ${LANG_ENGLISH} "Lunaris Agent is installed and runs as the $\"Lunaris Agent$\" Windows service (it starts at boot).$\r$\n$\r$\nTo join a Lunaris server: open Lunaris Agent from the Start menu and sign in or paste a join code, or download the installer again with the server's $\"Add computer$\" link.$\r$\n$\r$\nSettings, log: %ProgramData%\Lunaris."
LangString FinishPlain ${LANG_VIETNAMESE} "Lunaris Agent đã được cài và chạy như dịch vụ Windows $\"Lunaris Agent$\" (tự chạy khi bật máy).$\r$\n$\r$\nĐể nối vào một máy chủ Lunaris: mở Lunaris Agent trong menu Start rồi đăng nhập hoặc dán mã tham gia, hoặc tải lại bộ cài bằng link $\"Thêm máy tính$\" của máy chủ.$\r$\n$\r$\nThiết lập, nhật ký: %ProgramData%\Lunaris."
LangString FinishJoined ${LANG_ENGLISH} "All done. This computer has joined the Lunaris server and shows up there in a moment.$\r$\n$\r$\nLunaris Agent starts by itself with Windows. Its icon in the tray shows who is connected."
LangString FinishJoined ${LANG_VIETNAMESE} "Xong. Máy này đã được nối vào máy chủ Lunaris và sẽ hiện ra ở đó trong giây lát.$\r$\n$\r$\nLunaris Agent tự chạy cùng Windows. Biểu tượng của nó ở khay hệ thống cho biết ai đang kết nối."
LangString FinishJoinFailed ${LANG_ENGLISH} "Lunaris Agent is installed, but this computer could not join the server. The link may have expired: ask for a new one and run the new installer."
LangString FinishJoinFailed ${LANG_VIETNAMESE} "Đã cài Lunaris Agent nhưng máy này chưa nối được vào máy chủ. Có thể link đã hết hạn: hãy xin link mới và chạy lại bộ cài mới."
LangString JoiningServer ${LANG_ENGLISH} "Joining the Lunaris server..."
LangString JoiningServer ${LANG_VIETNAMESE} "Đang nối vào máy chủ Lunaris..."
LangString JoinFailed ${LANG_ENGLISH} "This computer could not join the Lunaris server:"
LangString JoinFailed ${LANG_VIETNAMESE} "Máy này chưa nối được vào máy chủ Lunaris:"

Function .onInit
  StrCpy $FinishText "$(FinishPlain)"
  ; The join code, if any, is in the last few kB: a line that starts with
  ; the mark (FileRead stops at line ends and NUL bytes).
  StrCpy $HasCode 0
  ClearErrors
  FileOpen $0 "$EXEPATH" r
  IfErrors code_done
  FileSeek $0 -4096 END
  code_loop:
    ClearErrors
    FileRead $0 $1 1024
    IfErrors code_close
    StrCpy $2 $1 14
    StrCmp $2 "#LUNARIS-JOIN " 0 code_loop
    StrCpy $HasCode 1
  code_close:
  FileClose $0
  code_done:
  Call ChooseDefaults
FunctionEnd

Function SkipWithCode
  StrCmp $HasCode 1 0 +2
    Abort
FunctionEnd


; The agent's Windows service (LunarisAgentService, `--install-service`, see
; agent/src/win_service.rs) runs the program from its install folder, which
; keeps the files in use. An install (also the app's silent update, `/S`)
; stops it before copying and starts it again afterwards when it was running.
Var ServiceWasRunning
Var ServiceExisted
Var HelperChosen
Var ShareChosen

; ---- Start menu shortcuts ------------------------------------------------------
; The shortcuts are every user's (the all-users Start menu): to 0.11 they
; were only in the Start menu of the account that ran the installer, which
; is an administrator's when a standard user installs, and SYSTEM's when the
; agent updates itself. The shell context is "all" only around the shortcut
; commands: $APPDATA and $DESKTOP elsewhere in this script mean this user's.
;
; OldUserShortcuts removes those earlier per-user shortcuts (and only them:
; the three links this installer made, and their folder when it is then
; empty): this account's, and every other person's of this computer, so that
; nobody keeps a second or a dead one. Used by the installer and the
; uninstaller, in the "current" context.
!macro OldUserShortcuts
  SetShellVarContext current
  Delete "$SMPROGRAMS\${APP}\${APP}.lnk"
  Delete "$SMPROGRAMS\${APP}\${TITLE}.lnk"
  Delete "$SMPROGRAMS\${APP}\Uninstall ${APP}.lnk"
  RMDir "$SMPROGRAMS\${APP}"
  nsExec::Exec 'powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$$n = $\'${APP}$\'; Get-CimInstance Win32_UserProfile | Where-Object { -not $$_.Special } | ForEach-Object { $$d = Join-Path (Join-Path $$_.LocalPath $\'AppData\Roaming\Microsoft\Windows\Start Menu\Programs$\') $$n; foreach ($$l in @($$n, $\'${TITLE}$\', ($\'Uninstall $\' + $$n))) { Remove-Item -LiteralPath (Join-Path $$d ($$l + $\'.lnk$\')) -Force -ErrorAction SilentlyContinue }; if ((Test-Path -LiteralPath $$d -PathType Container) -and -not (Get-ChildItem -LiteralPath $$d -Force)) { Remove-Item -LiteralPath $$d -Force -ErrorAction SilentlyContinue } }"'
  Pop $0
!macroend

; ---- Safe install / uninstall -------------------------------------------------
; The uninstaller removes only what the installer put there (install.log), never a
; whole folder, so a mistaken install folder cannot lose the user's own files.
Var LogFile

; An existing install folder must be empty or a previous install of this app
; (uninstaller + main exe). Result in $InstDirOk.
Var InstDirOk
Function CheckInstDir
  Push $0
  Push $1
  StrCpy $InstDirOk 1
  IfFileExists "$INSTDIR\*.*" 0 cid_done
  IfFileExists "$INSTDIR\uninstall.exe" 0 cid_scan
  IfFileExists "$INSTDIR\${EXE}" cid_done cid_scan
  cid_scan:
  FindFirst $0 $1 "$INSTDIR\*.*"
  cid_loop:
    StrCmp $1 "" cid_empty
    StrCmp $1 "." cid_next
    StrCmp $1 ".." cid_next
    FindClose $0
    StrCpy $InstDirOk 0
    Goto cid_done
  cid_next:
    FindNext $0 $1
    Goto cid_loop
  cid_empty:
    FindClose $0
  cid_done:
  Pop $1
  Pop $0
FunctionEnd

Function .onVerifyInstDir
  Call CheckInstDir
  StrCmp $InstDirOk 1 +2
    Abort
FunctionEnd

; Writes every file ("F|rel") and folder ("D|rel", after its contents) under
; $INSTDIR\<rel> to the log. Argument on the stack: rel ("" for the root).
Function LogDir
  Exch $R0
  Push $R1
  Push $R2
  Push $R3
  Push $R4
  StrCpy $R3 "$INSTDIR"
  StrCmp $R0 "" +2
    StrCpy $R3 "$INSTDIR\$R0"
  FindFirst $R1 $R2 "$R3\*.*"
  ld_loop:
    StrCmp $R2 "" ld_end
    StrCmp $R2 "." ld_next
    StrCmp $R2 ".." ld_next
    StrCpy $R4 "$R2"
    StrCmp $R0 "" +2
      StrCpy $R4 "$R0\$R2"
    IfFileExists "$R3\$R2\*.*" ld_dir ld_file
  ld_dir:
    Push $R4
    Call LogDir
    Goto ld_next
  ld_file:
    StrCmp $R4 "install.log" ld_next
    StrCmp $R4 "uninstall.exe" ld_next
    FileWrite $LogFile "F|$R4$\n"
  ld_next:
    FindNext $R1 $R2
    Goto ld_loop
  ld_end:
  FindClose $R1
  StrCmp $R0 "" +2
    FileWrite $LogFile "D|$R0$\n"
  Pop $R4
  Pop $R3
  Pop $R2
  Pop $R1
  Pop $R0
FunctionEnd

; 1 on the stack if the log path is unsafe (absolute, drive, or ..), else 0.
Function un.BadRel
  Exch $R0
  Push $R1
  Push $R2
  StrCpy $R1 0
  StrCpy $R2 $R0 1
  StrCmp $R2 "" br_bad
  StrCmp $R2 "\" br_bad
  StrCmp $R2 "/" br_bad
  br_loop:
    StrCpy $R2 $R0 2 $R1
    StrCmp $R2 ".." br_bad
    StrCpy $R2 $R0 1 $R1
    StrCmp $R2 "" br_good
    StrCmp $R2 ":" br_bad
    IntOp $R1 $R1 + 1
    Goto br_loop
  br_bad:
    StrCpy $R0 1
    Goto br_end
  br_good:
    StrCpy $R0 0
  br_end:
  Pop $R2
  Pop $R1
  Exch $R0
FunctionEnd

Section "-Files"
  Call CheckInstDir
  StrCmp $InstDirOk 1 +3
    MessageBox MB_OK|MB_ICONSTOP "The install folder $INSTDIR is not empty and is not a previous install. Choose an empty folder." /SD IDOK
    Abort
  ; Stop the agent service (if installed and running) so its files can be replaced.
  StrCpy $ServiceWasRunning 0
  StrCpy $ServiceExisted 0
  StrCpy $HelperChosen 0
  StrCpy $ShareChosen 0
  nsExec::Exec 'sc query LunarisAgentService'
  Pop $0
  StrCmp $0 0 0 +2
    StrCpy $ServiceExisted 1
  nsExec::Exec 'net stop LunarisAgentService'
  Pop $0
  StrCmp $0 0 0 svc_not_running
    StrCpy $ServiceWasRunning 1
  svc_not_running:
  ; Replace a running copy on upgrade (a viewer too: its files are here).
  nsExec::Exec 'taskkill /IM "${EXE}" /F'
  nsExec::Exec 'taskkill /IM "lunaris-approval-helper.exe" /F'
  nsExec::Exec 'taskkill /IM "${CLIENT}" /F'

  SetOutPath "$INSTDIR"
  File /r "..\..\lunaris-agent\*"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  ; The service runs this folder's exe as SYSTEM and the approval channel
  ; trusts its folder: only SYSTEM and Administrators may change it, even
  ; when a custom folder was chosen (/D=).
  nsExec::ExecToLog 'icacls "$INSTDIR" /inheritance:r /grant:r *S-1-5-18:(OI)(CI)F *S-1-5-32-544:(OI)(CI)F *S-1-5-32-545:(OI)(CI)RX'
  Pop $0
  StrCmp $0 0 +2 0
    Abort "Could not restrict access to $INSTDIR"
  WriteRegStr HKLM "Software\${APP}" "InstallDir" "$INSTDIR"

  ; The agent window is gone: its shortcuts and its "Start at login" entry
  ; (HKCU Run `--minimized`, this user's) of earlier versions go too.
  Delete "$DESKTOP\${APP}.lnk"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "LunarisAgent"
  ; The per-user Start menu shortcuts of earlier versions go; the shortcuts
  ; are every user's now (see OldUserShortcuts).
  !insertmacro OldUserShortcuts
  SetShellVarContext all
  CreateDirectory "$SMPROGRAMS\${APP}"
  CreateShortcut "$SMPROGRAMS\${APP}\Uninstall ${APP}.lnk" "$INSTDIR\uninstall.exe"
  ; Set again by the viewer and the helper components when they are chosen.
  Delete "$SMPROGRAMS\${APP}\${TITLE}.lnk"
  Delete "$SMPROGRAMS\${APP}\${APP}.lnk"
  SetShellVarContext current
  ; Set again by the helper component when it is chosen.
  DeleteRegValue HKLM "Software\Microsoft\Windows\CurrentVersion\Run" "LunarisAgentApproval"
  ; Set again by the sharing component when it is chosen.
  nsExec::Exec 'netsh advfirewall firewall delete rule name="${APP}"'
SectionEnd

; The viewer (lunaris-client.exe, Qt): "Lunaris" in the Start menu opens the
; computers of a server; a lunaris:// link of the server's web page opens its
; computer.
Section "Viewer (open computers from the server's web page)" SecViewer
  ; The "Lunaris Client" of earlier versions goes (its own uninstaller,
  ; silent and in place; the files it does not know of stay).
  ReadRegStr $0 HKLM "${OLD_CLIENT_UNINST}" "UninstallString"
  StrCmp $0 "" old_client_done
    ; The folder of its uninstaller ("<folder>\uninstall.exe", quoted).
    StrCpy $1 $0 "" 1
    StrCpy $1 $1 -15
    IfFileExists "$1\uninstall.exe" 0 old_client_key
      nsExec::Exec 'taskkill /IM "client-desktop.exe" /F'
      Pop $2
      DetailPrint "Removing the earlier Lunaris Client from $1"
      ExecWait '"$1\uninstall.exe" /S _?=$1'
      Delete "$1\uninstall.exe"
      RMDir "$1"
    old_client_key:
    DeleteRegKey HKLM "${OLD_CLIENT_UNINST}"
  old_client_done:

  SetOutPath "$INSTDIR"
  File /r "..\..\lunaris-client\*"
  ; lunaris:// opens it, for every user (and for this one, whose own entry
  ; may still name the earlier client; the viewer writes it again when it
  ; starts).
  WriteRegStr HKLM "Software\Classes\lunaris" "" "URL:Lunaris"
  WriteRegStr HKLM "Software\Classes\lunaris" "URL Protocol" ""
  WriteRegStr HKLM "Software\Classes\lunaris\shell\open\command" "" '"$INSTDIR\${CLIENT}" "%1"'
  WriteRegStr HKCU "Software\Classes\lunaris" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\lunaris\shell\open\command" "" '"$INSTDIR\${CLIENT}" "%1"'
  ; "Lunaris" in the Start menu: the app, started without a link (removed
  ; with the other shortcuts on uninstall).
  SetShellVarContext all
  CreateShortcut "$SMPROGRAMS\${APP}\${TITLE}.lnk" "$INSTDIR\${CLIENT}"
  SetShellVarContext current
SectionEnd

; Sharing this computer: the LunarisAgentService service runs the agent
; (installed and started below, in "-Service and records").
Section "Share this computer (Lunaris Agent service)" SecShare
  StrCpy $ShareChosen 1
!ifdef USBIP_SETUP
  ; The game mouse's driver setup, beside the agent: the server's
  ; administrators can install it later from the web or the viewer
  ; (agent/src/game_mouse/install.rs checks it by its SHA-256).
  SetOutPath "$INSTDIR\drivers"
  File "/oname=usbip-win2-setup.exe" "${USBIP_SETUP}"
  SetOutPath "$INSTDIR\licenses"
  File "/oname=usbip-win2-LICENSE.txt" "${USBIP_LICENSE}"
  SetOutPath "$INSTDIR"
!endif
  ; Let peers reach the agent directly (WebRTC P2P / WebTransport).
  nsExec::Exec 'netsh advfirewall firewall add rule name="${APP}" dir=in action=allow program="$INSTDIR\${EXE}" enable=yes'
SectionEnd

; The approval helper (optional, lunaris-approval-helper.exe beside the agent;
; approval-helper/): the agent runs as the Windows service (SYSTEM, no
; window), so this tray asks the person at the computer to accept connections
; made without the password (approval-channel/). The agent only lets a helper
; from its own folder answer. Started at logon for every user by the
; machine-wide Run key, unelevated in each user's own session; users can turn
; it off in Task Manager's Startup apps. Without it only the password lets
; anyone in.
Section "Approval helper (accept connections on this screen)" SecHelper
  SetOutPath "$INSTDIR"
  File /r "..\..\lunaris-approval-helper\*"
  StrCpy $HelperChosen 1
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Run" "LunarisAgentApproval" '"$INSTDIR\lunaris-approval-helper.exe"'
  ; "Lunaris Agent" in the Start menu: the window that takes the server's
  ; join code (removed with the other shortcuts on uninstall).
  SetShellVarContext all
  CreateShortcut "$SMPROGRAMS\${APP}\${APP}.lnk" "$INSTDIR\lunaris-approval-helper.exe" "--join"
  SetShellVarContext current
SectionEnd

; The game mouse's driver: usbip-win2 (BSD-2-Clause, Vadym Hrynchyshyn,
; https://github.com/vadimgrn/usbip-win2; Microsoft-signed drivers), a USB/IP
; client for Windows. The agent serves a USB mouse on the loopback address
; and plugs it in with it: games with a kernel anti-cheat (Riot Vanguard)
; drop injected mouse moves but take a USB mouse's. Installed with its own
; silent setup, kept when it is there already (any version: its owner's), and
; left on uninstall (it is listed in Apps on its own). Not ticked in a silent
; install; the agent can install it later on the server's request.
!ifdef USBIP_SETUP
!ifndef USBIP_LICENSE
  !error "USBIP_SETUP needs USBIP_LICENSE (usbip-win2's LICENSE.txt)"
!endif
Section "Game mouse driver (usbip-win2)" SecGameMouse
  SetRegView 64
  ReadRegStr $0 HKLM "${USBIP_UNINST}" "DisplayVersion"
  SetRegView 32
  ${If} $0 != ""
    DetailPrint "usbip-win2 $0 is installed already"
  ${Else}
    ; Its setup, also kept beside the agent (the "Share" section puts it
    ; there; this one may be ticked alone).
    SetOutPath "$INSTDIR\drivers"
    File "/oname=usbip-win2-setup.exe" "${USBIP_SETUP}"
    SetOutPath "$INSTDIR\licenses"
    File "/oname=usbip-win2-LICENSE.txt" "${USBIP_LICENSE}"
    SetOutPath "$INSTDIR"
    DetailPrint "Installing usbip-win2 (the game mouse's driver)"
    ; It asks for a restart; the mouse plugs in without one.
    ExecWait '"$INSTDIR\drivers\usbip-win2-setup.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /NOCANCEL /SP-' $1
    DetailPrint "usbip-win2 setup ended with $1"
  ${EndIf}
SectionEnd
!endif

; The virtual screen: the Virtual Display Driver (MIT, VirtualDrivers,
; https://github.com/VirtualDrivers/Virtual-Display-Driver; an IddCx
; user-mode driver signed through SignPath). Installed with sharing, its
; device off: the agent turns it on while a viewer shows the screen
; "Virtual screen" (any size, no monitor needed) and off after.
!ifdef VDD_DIR
!ifndef VDD_LICENSE
  !error "VDD_DIR needs VDD_LICENSE (the Virtual Display Driver's LICENSE)"
!endif
Section "Virtual screen (Virtual Display Driver)" SecVirtualDisplay
  SetOutPath "$INSTDIR\drivers\vdd"
  File "${VDD_DIR}\MttVDD.inf"
  File "${VDD_DIR}\MttVDD.cat"
  File "${VDD_DIR}\MttVDD.dll"
!ifdef VDD_WIN10_DIR
  ; Windows 10 takes an older release (26.12.x makes no monitor there); the
  ; agent picks the folder by the Windows build.
  SetOutPath "$INSTDIR\drivers\vdd-win10"
  File "${VDD_WIN10_DIR}\MttVDD.inf"
  File "${VDD_WIN10_DIR}\MttVDD.cat"
  File "${VDD_WIN10_DIR}\MttVDD.dll"
!endif
  SetOutPath "$INSTDIR\licenses"
  File "/oname=Virtual-Display-Driver-LICENSE.txt" "${VDD_LICENSE}"
  SetOutPath "$INSTDIR"
  DetailPrint "Installing the virtual screen (turned off until a viewer shows it)"
  nsExec::ExecToLog '"$INSTDIR\${EXE}" virtual-display install'
  Pop $1
  DetailPrint "Virtual screen install ended with $1"
SectionEnd
!endif

Section "-Service and records"
  ; Record what was installed so the uninstaller removes exactly that.
  FileOpen $LogFile "$INSTDIR\install.log" w
  Push ""
  Call LogDir
  FileClose $LogFile

  WriteRegStr HKLM "${UNINST}" "DisplayName" "${TITLE}"
  WriteRegStr HKLM "${UNINST}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINST}" "Publisher" "Lunaris"
  WriteRegStr HKLM "${UNINST}" "DisplayIcon" '"$INSTDIR\${EXE}"'
  WriteRegStr HKLM "${UNINST}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKLM "${UNINST}" "URLInfoAbout" "https://github.com/collyn/lunaris"
  WriteRegDWORD HKLM "${UNINST}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINST}" "NoRepair" 1

  ; Not shared: no service (one there is removed: sharing was unticked).
  StrCmp $ShareChosen 1 share_on
    StrCpy $FinishText "$(FinishViewer)"
    StrCmp $ServiceExisted 1 0 svc_done
      DetailPrint "This computer is no longer shared: removing the Lunaris Agent service"
      nsExec::ExecToLog '"$INSTDIR\${EXE}" --uninstall-service'
  ; The virtual screen's device and driver (nothing when it was not installed).
  IfFileExists "$INSTDIR\drivers\vdd\MttVDD.inf" 0 +2
    nsExec::ExecToLog '"$INSTDIR\${EXE}" virtual-display uninstall'
      Pop $0
    Goto svc_done
  share_on:
  ; The service: created on a first install (start at boot, started now), on
  ; an upgrade only started again when it was running (an administrator may
  ; have stopped it on purpose).
  StrCmp $ServiceExisted 1 svc_upgrade
    ; The settings of the agent window of earlier versions (this user's
    ; %APPDATA%) become the service's, when it has none yet.
    StrCpy $1 0
    ReadEnvStr $2 ProgramData
    IfFileExists "$2\Lunaris\agent_config.json" +3
    IfFileExists "$APPDATA\lunaris-agent\agent_config.json" 0 +2
      StrCpy $1 1
    nsExec::ExecToLog '"$INSTDIR\${EXE}" --install-service'
    Pop $0
    StrCmp $0 0 +2
      MessageBox MB_OK|MB_ICONEXCLAMATION "The Lunaris Agent service could not be installed (exit code $0). Run $\"$INSTDIR\${EXE}$\" --install-service from an elevated prompt." /SD IDOK
    StrCmp $1 1 0 svc_done
      ; That file is the user's own and any program of the user could have
      ; written it (another server address for the SYSTEM service): it is
      ; taken only when it is a plain file owned by this user (or by
      ; Administrators: earlier agents ran elevated), the server it names is
      ; shown in the details, and an interactive install asks first. The
      ; path goes through the environment (no quoting problems).
      System::Call 'Kernel32::SetEnvironmentVariable(t "LUNARIS_IMPORT_CONFIG", t "$APPDATA\lunaris-agent\agent_config.json")i'
      nsExec::ExecToStack 'powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$$ErrorActionPreference = $\'Stop$\'; $$p = $$env:LUNARIS_IMPORT_CONFIG; if ((Get-Item -LiteralPath $$p -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) { $\'a link$\'; exit 2 }; $$o = (Get-Acl -LiteralPath $$p).GetOwner([Security.Principal.SecurityIdentifier]).Value; $$me = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value; if ($$o -ne $$me -and $$o -ne $\'S-1-5-32-544$\') { $\'owned by $\' + $$o; exit 3 }; $$u = (Get-Content -LiteralPath $$p -Raw | ConvertFrom-Json).server_url; if (-not $$u) { $$u = $\'(none)$\' }; [string]$$u"'
      Pop $0
      Pop $3
      StrCmp $0 0 imp_check_ok
        DetailPrint "Not importing $APPDATA\lunaris-agent\agent_config.json: $3"
        Goto svc_done
      imp_check_ok:
      DetailPrint "Settings of this user's earlier Lunaris Agent: $APPDATA\lunaris-agent\agent_config.json, server $3"
      IfSilent imp_do
      MessageBox MB_YESNO|MB_ICONQUESTION "This user ran an earlier Lunaris Agent. Use its settings for the agent service?$\r$\n$\r$\nServer: $3$\r$\n$\r$\nChoose No unless you know this server. The agent can join a server later from the server's web page." /SD IDYES IDYES imp_do
        DetailPrint "Earlier settings not imported (declined)"
        Goto svc_done
      imp_do:
      nsExec::ExecToLog '"$INSTDIR\${EXE}" --system --import-config "$APPDATA\lunaris-agent\agent_config.json" status'
      Pop $0
      nsExec::Exec 'net stop LunarisAgentService'
      Pop $0
      nsExec::Exec 'net start LunarisAgentService'
      Pop $0
    Goto svc_done
  svc_upgrade:
  StrCmp $ServiceWasRunning 1 0 svc_done
    nsExec::Exec 'net start LunarisAgentService'
    Pop $0
  svc_done:

  ; Downloaded with an "Add computer" link: the agent joins that server
  ; (`--join @<this installer>`, exit code 4: no code here after all) and the
  ; service starts again with it.
  StrCmp $HasCode 1 0 join_done
  StrCmp $ShareChosen 1 0 join_done
    DetailPrint "$(JoiningServer)"
    nsExec::ExecToStack '"$INSTDIR\${EXE}" --system --join "@$EXEPATH"'
    Pop $0
    Pop $1
    DetailPrint "$1"
    StrCmp $0 0 join_ok
    StrCmp $0 4 join_done
      MessageBox MB_OK|MB_ICONEXCLAMATION "$(JoinFailed)$\r$\n$\r$\n$1" /SD IDOK
      StrCpy $FinishText "$(FinishJoinFailed)"
      Goto join_done
    join_ok:
      nsExec::Exec 'net stop LunarisAgentService'
      Pop $0
      nsExec::Exec 'net start LunarisAgentService'
      Pop $0
      StrCpy $FinishText "$(FinishJoined)"
  join_done:

  ; The helper for the person installing, now (unelevated, through Explorer);
  ; everyone else gets it at their next logon.
  StrCmp $HelperChosen 1 0 helper_done
  IfSilent helper_silent
    Exec '"$WINDIR\explorer.exe" "$INSTDIR\lunaris-approval-helper.exe"'
    Goto helper_done
  helper_silent:
    ; A silent install is the agent's update from the server: it runs as
    ; the service, in nobody's session, and the helper that was running was
    ; stopped above to replace its file. Without this the tray icon stayed
    ; gone until the next logon. The helper is started again for the person
    ; at the console, as that person and unelevated: a task of theirs that
    ; runs only while they are logged on, run once and removed (the helper
    ; stays). Nothing when nobody is logged on: the Run key starts it then.
    System::Call 'Kernel32::SetEnvironmentVariable(t "LUNARIS_HELPER_EXE", t "$INSTDIR\lunaris-approval-helper.exe")i'
    nsExec::Exec 'powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$$ErrorActionPreference = $\'Stop$\'; $$u = (Get-CimInstance Win32_ComputerSystem).UserName; if ($$u) { $$t = $\'LunarisApprovalHelperStart$\'; Register-ScheduledTask -TaskName $$t -Force -Action (New-ScheduledTaskAction -Execute $$env:LUNARIS_HELPER_EXE) -Principal (New-ScheduledTaskPrincipal -UserId $$u -LogonType Interactive -RunLevel Limited) | Out-Null; Start-ScheduledTask $$t; Start-Sleep -Seconds 2; Unregister-ScheduledTask $$t -Confirm:$$false }"'
    Pop $0
  helper_done:
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecViewer} "The window of a remote computer, opened from the Lunaris server's web page (lunaris:// links)."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecShare} "Share this computer: the agent runs as the Lunaris Agent Windows service and is managed from the server's web page."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecHelper} "With sharing: a tray program that asks the person at this computer before anyone connects without the password, and shows the chat."
!ifdef USBIP_SETUP
  !insertmacro MUI_DESCRIPTION_TEXT ${SecGameMouse} "With sharing: usbip-win2, the driver of the agent's game mouse, for games whose anti-cheat ignores injected mouse moves (League of Legends). Not installed when it is there already."
!endif
!ifdef VDD_DIR
  !insertmacro MUI_DESCRIPTION_TEXT ${SecVirtualDisplay} "With sharing: a virtual screen that viewers can show at any size, with no monitor. Installed turned off; on only while a viewer shows it."
!endif
!insertmacro MUI_FUNCTION_DESCRIPTION_END

; What is ticked at first: the viewer always; sharing and its tray when the
; computer shares already (the service is there), when this installer
; carries a join code, and when it runs silently (the server's one-line
; install, the agent's own update from the server); not for a computer that
; only views others (they can be ticked).
Function ChooseDefaults
  nsExec::Exec 'sc query LunarisAgentService'
  Pop $0
  StrCmp $0 0 cd_share
  StrCmp $HasCode 1 cd_share
  IfSilent cd_share
    SectionSetFlags ${SecShare} 0
    SectionSetFlags ${SecHelper} 0
!ifdef USBIP_SETUP
    SectionSetFlags ${SecGameMouse} 0
!endif
!ifdef VDD_DIR
    SectionSetFlags ${SecVirtualDisplay} 0
!endif
  cd_share:
!ifdef USBIP_SETUP
  ; A silent install (the server's one-line install, the agent's own update)
  ; adds no driver unasked: the person installs it from here or the
  ; computer's page.
  IfSilent 0 +2
    SectionSetFlags ${SecGameMouse} 0
!endif
FunctionEnd

Section "Uninstall"
  ; The service first (it runs the program from this folder).
  nsExec::ExecToLog '"$INSTDIR\${EXE}" --uninstall-service'
  nsExec::Exec 'taskkill /IM "${EXE}" /F'
  nsExec::Exec 'taskkill /IM "lunaris-approval-helper.exe" /F'
  nsExec::Exec 'taskkill /IM "${CLIENT}" /F'
  ; lunaris:// links: the viewer's (this user's own entry too when it names it).
  ReadRegStr $0 HKLM "Software\Classes\lunaris\shell\open\command" ""
  StrCmp $0 '"$INSTDIR\${CLIENT}" "%1"' 0 +2
    DeleteRegKey HKLM "Software\Classes\lunaris"
  ReadRegStr $0 HKCU "Software\Classes\lunaris\shell\open\command" ""
  StrCmp $0 '"$INSTDIR\${CLIENT}" "%1"' 0 +2
    DeleteRegKey HKCU "Software\Classes\lunaris"
  ; "Start at login" entry of the agent window of earlier versions (current user).
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "LunarisAgent"
  DeleteRegValue HKLM "Software\Microsoft\Windows\CurrentVersion\Run" "LunarisAgentApproval"
  nsExec::Exec 'netsh advfirewall firewall delete rule name="${APP}"'

  ; The Start menu shortcuts: every user's, and the per-user ones an earlier
  ; version left (see OldUserShortcuts).
  SetShellVarContext all
  Delete "$SMPROGRAMS\${APP}\${APP}.lnk"
  Delete "$SMPROGRAMS\${APP}\${TITLE}.lnk"
  Delete "$SMPROGRAMS\${APP}\Uninstall ${APP}.lnk"
  RMDir "$SMPROGRAMS\${APP}"
  !insertmacro OldUserShortcuts
  Delete "$DESKTOP\${APP}.lnk"

  DeleteRegKey HKLM "${UNINST}"
  DeleteRegKey HKLM "Software\${APP}"
  ; Remove what the installer recorded, then the folder only if it is now empty.
  IfFileExists "$INSTDIR\install.log" 0 un_nolog
  FileOpen $0 "$INSTDIR\install.log" r
  un_loop:
    FileRead $0 $1
    StrCmp $1 "" un_done
  un_trim:
    StrCpy $2 $1 1 -1
    StrCmp $2 "$\n" un_cut
    StrCmp $2 "$\r" un_cut
    Goto un_trimmed
  un_cut:
    StrCpy $1 $1 -1
    Goto un_trim
  un_trimmed:
    StrCpy $2 $1 2
    StrCpy $3 $1 "" 2
    Push $3
    Call un.BadRel
    Pop $4
    StrCmp $4 1 un_loop
    StrCmp $2 "F|" un_file
    StrCmp $2 "D|" un_dir
    Goto un_loop
  un_file:
    Delete "$INSTDIR\$3"
    Goto un_loop
  un_dir:
    RMDir "$INSTDIR\$3"
    Goto un_loop
  un_done:
  FileClose $0
  Delete "$INSTDIR\install.log"
  un_nolog:
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  ; Settings in %ProgramData%\Lunaris (the service's) and
  ; %APPDATA%\lunaris-agent are kept.
SectionEnd
