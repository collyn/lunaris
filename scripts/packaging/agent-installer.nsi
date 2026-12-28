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
; The first page asks what Lunaris is for (PurposePage): control and be
; controlled (the default), control only, be controlled only, a server of
; one's own, or the parts one by one (the components page). Unchosen, the
; agent program is there but nothing of it runs.
;
; With /DSERVER_SETUP=<path of the server's own installer>
; (server-installer.nsi, built first), the component "Lunaris server" runs
; it silently: the server keeps its own folder, service, data and entry in
; Apps, and is removed there (this installer and its uninstaller never
; remove it). An agent installed with it joins it.
;
; Silent (/S), for many computers: /PURPOSE=both | control | share | server
; (server, app and agent) | server-only. Without it: what is installed is
; kept, and the agent's service is added (the server's one-line install);
; with /UPDATE (the agent's own update) nothing is added. The choices are
; kept in HKLM\Software\Lunaris Agent (Parts = 1: Viewer, Helper,
; VirtualScreen; sharing is the service itself).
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
!include "nsDialogs.nsh"
!include "FileFunc.nsh"
!include "WordFunc.nsh"
!include "Sections.nsh"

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
; The descriptions under the list: the names have room.
!define MUI_COMPONENTSPAGE_SMALLDESC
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
Var Purpose          ; both | control | share | server | custom
Var ServerUse        ; 1: with "server", the app and the agent too
Var Updating         ; 1: /UPDATE, the agent's own update
Var PurposeAsked     ; /PURPOSE=..., "" for none
Var ServerPort       ; the server installed now, "" for none
Var ServerCodeFile   ; its one-time setup code, until it has an account

; The last page: open the app, set the server up. Shown when they apply
; (FinishShow).
!define MUI_FINISHPAGE_TEXT_LARGE
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "$(RunLunaris)"
!define MUI_FINISHPAGE_RUN_FUNCTION OpenLunaris
!define MUI_FINISHPAGE_SHOWREADME ""
!define MUI_FINISHPAGE_SHOWREADME_TEXT "$(RunServerSetup)"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION OpenServerSetup

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\..\LICENSE"
Page custom PurposePage PurposeLeave
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipUnlessCustom
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE ComponentsLeave
!insertmacro MUI_PAGE_COMPONENTS
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipWithCode
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_PAGE_CUSTOMFUNCTION_SHOW FinishShow
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Vietnamese"

LangString FinishViewer ${LANG_ENGLISH} "Lunaris is installed. Open it, type the ID of the other computer and its password.$\r$\n$\r$\nThis computer cannot be controlled. To change that, run this installer again."
LangString FinishViewer ${LANG_VIETNAMESE} "Đã cài Lunaris. Mở ứng dụng, nhập ID và mật khẩu của máy kia.$\r$\n$\r$\nKhông ai điều khiển được máy này. Muốn đổi, chạy lại bộ cài."
LangString FinishBoth ${LANG_ENGLISH} "Lunaris is installed.$\r$\n$\r$\nTo control another computer, open Lunaris and type its ID.$\r$\n$\r$\nTo let someone control this one, turn it on in Lunaris: your ID and password are shown there. Until then nobody gets in by ID."
LangString FinishBoth ${LANG_VIETNAMESE} "Đã cài Lunaris.$\r$\n$\r$\nĐể điều khiển máy khác, mở Lunaris và nhập ID của máy đó.$\r$\n$\r$\nĐể người khác điều khiển máy này, bật trong Lunaris: ID và mật khẩu hiện ở đó. Khi chưa bật, không ai vào được bằng ID."
LangString FinishPlain ${LANG_ENGLISH} "Lunaris is installed and starts with Windows.$\r$\n$\r$\nOpen it from its icon in the tray to turn on the ID and see the password, or to join a Lunaris server.$\r$\n$\r$\nSettings, log: %ProgramData%\Lunaris."
LangString FinishPlain ${LANG_VIETNAMESE} "Đã cài Lunaris, tự chạy cùng Windows.$\r$\n$\r$\nMở từ biểu tượng ở khay hệ thống để bật ID và xem mật khẩu, hoặc để tham gia một máy chủ Lunaris.$\r$\n$\r$\nThiết lập, nhật ký: %ProgramData%\Lunaris."
LangString FinishServer ${LANG_ENGLISH} "The Lunaris server runs on this computer. Keep it on.$\r$\n$\r$\nNext, choose the administrator's name and password on its page, http://localhost:$ServerPort, then sign in to Lunaris with them."
LangString FinishServer ${LANG_VIETNAMESE} "Máy chủ Lunaris đang chạy trên máy này. Hãy để máy luôn bật.$\r$\n$\r$\nTiếp theo, đặt tên và mật khẩu quản trị ở trang http://localhost:$ServerPort, rồi dùng tài khoản đó để đăng nhập trong Lunaris."
LangString RunLunaris ${LANG_ENGLISH} "Open Lunaris"
LangString RunLunaris ${LANG_VIETNAMESE} "Mở Lunaris"
LangString RunServerSetup ${LANG_ENGLISH} "Create the administrator account now"
LangString RunServerSetup ${LANG_VIETNAMESE} "Tạo tài khoản quản trị ngay"
LangString PurposeTitle ${LANG_ENGLISH} "What is Lunaris for on this computer?"
LangString PurposeTitle ${LANG_VIETNAMESE} "Bạn dùng Lunaris trên máy này để làm gì?"
LangString PurposeSub ${LANG_ENGLISH} "You can change this later: run the installer again."
LangString PurposeSub ${LANG_VIETNAMESE} "Có thể đổi sau này: chạy lại bộ cài."
LangString PurposeBoth ${LANG_ENGLISH} "Control other computers and be controlled (recommended)"
LangString PurposeBoth ${LANG_VIETNAMESE} "Điều khiển máy khác và cho điều khiển máy này (khuyên dùng)"
LangString PurposeBothSub ${LANG_ENGLISH} "Nobody gets in by ID until you turn it on in Lunaris."
LangString PurposeBothSub ${LANG_VIETNAMESE} "Khi bạn chưa bật trong Lunaris thì không ai vào được bằng ID."
LangString PurposeControl ${LANG_ENGLISH} "Only control other computers"
LangString PurposeControl ${LANG_VIETNAMESE} "Chỉ điều khiển máy khác"
LangString PurposeControlSub ${LANG_ENGLISH} "Nothing runs in the background."
LangString PurposeControlSub ${LANG_VIETNAMESE} "Không có gì chạy nền."
LangString PurposeShare ${LANG_ENGLISH} "Only be controlled"
LangString PurposeShare ${LANG_VIETNAMESE} "Chỉ cho điều khiển máy này"
LangString PurposeShareSub ${LANG_ENGLISH} "For a computer nobody sits at, or at work."
LangString PurposeShareSub ${LANG_VIETNAMESE} "Cho máy không có người ngồi, hoặc máy ở công ty."
LangString PurposeServer ${LANG_ENGLISH} "Set up a Lunaris server of your own"
LangString PurposeServer ${LANG_VIETNAMESE} "Lập máy chủ Lunaris riêng"
LangString PurposeServerSub ${LANG_ENGLISH} "For many computers and accounts. This computer must stay on. If there is a server already, join that one instead."
LangString PurposeServerSub ${LANG_VIETNAMESE} "Để quản lý nhiều máy và tài khoản. Máy này phải luôn bật. Nếu đã có máy chủ, hãy tham gia máy chủ đó."
LangString PurposeServerUse ${LANG_ENGLISH} "Also control and be controlled on this computer"
LangString PurposeServerUse ${LANG_VIETNAMESE} "Dùng cả máy này để điều khiển và được điều khiển"
LangString PurposeCustom ${LANG_ENGLISH} "Choose the parts myself"
LangString PurposeCustom ${LANG_VIETNAMESE} "Tự chọn từng phần"
LangString PurposeUnshare ${LANG_ENGLISH} "This computer can be controlled now. With this choice it no longer can. Continue?"
LangString PurposeUnshare ${LANG_VIETNAMESE} "Máy này đang cho phép điều khiển. Với lựa chọn này sẽ không ai điều khiển được nữa. Tiếp tục?"
LangString NeedPart ${LANG_ENGLISH} "Choose at least one of: the app, sharing this computer, the server."
LangString NeedPart ${LANG_VIETNAMESE} "Chọn ít nhất một phần: ứng dụng, cho điều khiển máy này, hoặc máy chủ."
LangString NameViewer ${LANG_ENGLISH} "Control other computers (the Lunaris app)"
LangString NameViewer ${LANG_VIETNAMESE} "Điều khiển máy khác (ứng dụng Lunaris)"
LangString NameShare ${LANG_ENGLISH} "Let this computer be controlled (Windows service)"
LangString NameShare ${LANG_VIETNAMESE} "Cho điều khiển máy này (dịch vụ Windows)"
LangString NameHelper ${LANG_ENGLISH} "Tray icon (who is connected, chat)"
LangString NameHelper ${LANG_VIETNAMESE} "Biểu tượng khay (ai đang kết nối, trò chuyện)"
LangString NameMouse ${LANG_ENGLISH} "Game mouse driver (usbip-win2)"
LangString NameMouse ${LANG_VIETNAMESE} "Trình điều khiển chuột cho game (usbip-win2)"
LangString NameScreen ${LANG_ENGLISH} "Virtual screen (Virtual Display Driver)"
LangString NameScreen ${LANG_VIETNAMESE} "Màn hình ảo (Virtual Display Driver)"
LangString NameServer ${LANG_ENGLISH} "Lunaris server"
LangString NameServer ${LANG_VIETNAMESE} "Máy chủ Lunaris"
LangString AboutViewer ${LANG_ENGLISH} "Opens other computers by ID, or those of a Lunaris server."
LangString AboutViewer ${LANG_VIETNAMESE} "Mở máy khác bằng ID, hoặc các máy của một máy chủ Lunaris."
LangString AboutShare ${LANG_ENGLISH} "Runs in the background, also before anyone signs in to Windows."
LangString AboutShare ${LANG_VIETNAMESE} "Chạy nền, kể cả khi chưa ai đăng nhập Windows."
LangString AboutHelper ${LANG_ENGLISH} "Shows who is connected, asks before anyone connects without the password, and shows the chat."
LangString AboutHelper ${LANG_VIETNAMESE} "Cho biết ai đang kết nối, hỏi trước khi có người vào không cần mật khẩu, và hiện trò chuyện."
LangString AboutMouse ${LANG_ENGLISH} "For games whose anti-cheat ignores injected mouse moves (League of Legends). Not installed when it is there already."
LangString AboutMouse ${LANG_VIETNAMESE} "Cho game có chống gian lận bỏ qua chuột giả lập (League of Legends). Bỏ qua nếu đã có sẵn."
LangString AboutScreen ${LANG_ENGLISH} "A screen of any size with no monitor. Turned off; on only while someone views it."
LangString AboutScreen ${LANG_VIETNAMESE} "Màn hình mọi kích thước, không cần màn hình thật. Luôn tắt, chỉ bật khi có người xem."
LangString AboutServer ${LANG_ENGLISH} "Accounts, computers and a web page for them. In its own folder, and removed on its own in Apps."
LangString AboutServer ${LANG_VIETNAMESE} "Tài khoản, danh sách máy và trang quản lý. Nằm ở thư mục riêng, gỡ riêng trong Ứng dụng."
LangString InstallingServer ${LANG_ENGLISH} "Installing the Lunaris server..."
LangString InstallingServer ${LANG_VIETNAMESE} "Đang cài máy chủ Lunaris..."
LangString ServerFailed ${LANG_ENGLISH} "The Lunaris server could not be installed. Everything else is installed."
LangString ServerFailed ${LANG_VIETNAMESE} "Chưa cài được máy chủ Lunaris. Các phần khác đã cài xong."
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
  StrCpy $ServerPort ""
  StrCpy $ServerUse 1
  StrCpy $Updating 0
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/UPDATE" $R1
  ${IfNot} ${Errors}
    StrCpy $Updating 1
  ${EndIf}
  ClearErrors
  ${GetOptions} $R0 "/PURPOSE=" $PurposeAsked
  ${If} ${Errors}
    StrCpy $PurposeAsked ""
  ${EndIf}
  ${Select} $PurposeAsked
    ${Case5} "" "both" "control" "share" "server"
    ${Case} "server-only"
    ${CaseElse}
      MessageBox MB_OK|MB_ICONSTOP "/PURPOSE=both, control, share, server or server-only" /SD IDOK
      SetErrorLevel 2
      Quit
  ${EndSelect}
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

Function SkipUnlessCustom
  ${If} $HasCode == 1
  ${OrIf} $Purpose != "custom"
    Abort
  ${EndIf}
FunctionEnd

; ---- What is this computer for -------------------------------------------------
Var PurposeRadio     ; the five choices, in the order of the page
Var PurposeRadio2
Var PurposeRadio3
Var PurposeRadio4
Var PurposeRadio5
Var ServerUseBox

!macro PurposeChoice Var Top Text Value
  ${NSD_CreateRadioButton} 0 ${Top}u 100% 10u "${Text}"
  Pop ${Var}
  ${NSD_OnClick} ${Var} PurposeClicked
  ${If} $Purpose == "${Value}"
    ${NSD_Check} ${Var}
  ${EndIf}
!macroend
!macro PurposeNote Top Lines Text
  ${NSD_CreateLabel} 12u ${Top}u 95% ${Lines}u "${Text}"
  Pop $0
  SetCtlColors $0 "666666" transparent
!macroend

Function PurposePage
  ${If} $HasCode == 1
    Abort
  ${EndIf}
  !insertmacro MUI_HEADER_TEXT "$(PurposeTitle)" "$(PurposeSub)"
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}
  !insertmacro PurposeChoice $PurposeRadio 0 "$(PurposeBoth)" both
  !insertmacro PurposeNote 11 9 "$(PurposeBothSub)"
  !insertmacro PurposeChoice $PurposeRadio2 24 "$(PurposeControl)" control
  !insertmacro PurposeNote 35 9 "$(PurposeControlSub)"
  !insertmacro PurposeChoice $PurposeRadio3 48 "$(PurposeShare)" share
  !insertmacro PurposeNote 59 9 "$(PurposeShareSub)"
!ifdef SERVER_SETUP
  !insertmacro PurposeChoice $PurposeRadio4 72 "$(PurposeServer)" server
  !insertmacro PurposeNote 83 18 "$(PurposeServerSub)"
  ${NSD_CreateCheckBox} 12u 102u 95% 10u "$(PurposeServerUse)"
  Pop $ServerUseBox
  ${If} $ServerUse == 1
    ${NSD_Check} $ServerUseBox
  ${EndIf}
!endif
  !insertmacro PurposeChoice $PurposeRadio5 118 "$(PurposeCustom)" custom
  Call PurposeEnable
  nsDialogs::Show
FunctionEnd

Function PurposeClicked
  Pop $0
  Call PurposeRead
  Call PurposeEnable
FunctionEnd

Function PurposeEnable
!ifdef SERVER_SETUP
  ${If} $Purpose == "server"
    EnableWindow $ServerUseBox 1
  ${Else}
    EnableWindow $ServerUseBox 0
  ${EndIf}
!endif
FunctionEnd

Function PurposeRead
  ${NSD_GetState} $PurposeRadio $0
  ${If} $0 == ${BST_CHECKED}
    StrCpy $Purpose "both"
  ${EndIf}
  ${NSD_GetState} $PurposeRadio2 $0
  ${If} $0 == ${BST_CHECKED}
    StrCpy $Purpose "control"
  ${EndIf}
  ${NSD_GetState} $PurposeRadio3 $0
  ${If} $0 == ${BST_CHECKED}
    StrCpy $Purpose "share"
  ${EndIf}
!ifdef SERVER_SETUP
  ${NSD_GetState} $PurposeRadio4 $0
  ${If} $0 == ${BST_CHECKED}
    StrCpy $Purpose "server"
  ${EndIf}
  ${NSD_GetState} $ServerUseBox $0
  StrCpy $ServerUse 0
  ${If} $0 == ${BST_CHECKED}
    StrCpy $ServerUse 1
  ${EndIf}
!endif
  ${NSD_GetState} $PurposeRadio5 $0
  ${If} $0 == ${BST_CHECKED}
    StrCpy $Purpose "custom"
  ${EndIf}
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

!macro RecordPart Name Section
  StrCpy $0 0
  ${If} ${SectionIsSelected} ${Section}
    StrCpy $0 1
  ${EndIf}
  WriteRegDWORD HKLM "Software\${APP}" "${Name}" $0
!macroend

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
Section "$(NameViewer)" SecViewer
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
Section "$(NameShare)" SecShare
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
Section "$(NameHelper)" SecHelper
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
Section "$(NameMouse)" SecGameMouse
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
Section "$(NameScreen)" SecVirtualDisplay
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

; The server: its own installer (server-installer.nsi), run silently. A
; newer one on this computer (it updates itself) stays.
!ifdef SERVER_SETUP
Section /o "$(NameServer)" SecServer
  StrCpy $1 ""
  nsExec::Exec 'sc query LunarisServer'
  Pop $0
  ${If} $0 == 0
    ReadRegStr $1 HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lunaris Server" "DisplayVersion"
  ${EndIf}
  StrCpy $2 0
  ${If} $1 != ""
    ${VersionCompare} "$1" "${VERSION}" $2
  ${EndIf}
  ${If} $2 == 1
    DetailPrint "Lunaris server $1 is newer: kept"
    StrCpy $0 0
  ${Else}
    DetailPrint "$(InstallingServer)"
    InitPluginsDir
    File "/oname=$PLUGINSDIR\lunaris-server-setup.exe" "${SERVER_SETUP}"
    ExecWait '"$PLUGINSDIR\lunaris-server-setup.exe" /S' $0
    Delete "$PLUGINSDIR\lunaris-server-setup.exe"
  ${EndIf}
  ${If} $0 == 0
    ; Its installer says which port it serves.
    ReadRegStr $ServerPort HKLM "Software\Lunaris Server" "Port"
    ${If} $ServerPort == ""
      StrCpy $ServerPort "8090"
    ${EndIf}
    SetShellVarContext all
    StrCpy $ServerCodeFile "$APPDATA\Lunaris\Server\setup_code.txt"
    SetShellVarContext current
  ${Else}
    DetailPrint "The server's installer ended with $0"
    SetErrorLevel 3
    MessageBox MB_OK|MB_ICONEXCLAMATION "$(ServerFailed)" /SD IDOK
  ${EndIf}
SectionEnd
!endif

Section "-Service and records"
  ; Parts of an earlier install that are not chosen any more: their program
  ; goes, so that nothing starts it (the libraries may be another part's).
  ${IfNot} ${SectionIsSelected} ${SecViewer}
    Delete "$INSTDIR\${CLIENT}"
    ReadRegStr $0 HKLM "Software\Classes\lunaris\shell\open\command" ""
    ${If} $0 == '"$INSTDIR\${CLIENT}" "%1"'
      DeleteRegKey HKLM "Software\Classes\lunaris"
    ${EndIf}
    ReadRegStr $0 HKCU "Software\Classes\lunaris\shell\open\command" ""
    ${If} $0 == '"$INSTDIR\${CLIENT}" "%1"'
      DeleteRegKey HKCU "Software\Classes\lunaris"
    ${EndIf}
  ${EndIf}
  ${If} $HelperChosen != 1
    Delete "$INSTDIR\lunaris-approval-helper.exe"
  ${EndIf}
  ; What was chosen, for the next install (ChooseDefaults).
  WriteRegDWORD HKLM "Software\${APP}" "Parts" 1
  !insertmacro RecordPart "Viewer" ${SecViewer}
  !insertmacro RecordPart "Helper" ${SecHelper}
!ifdef VDD_DIR
  !insertmacro RecordPart "VirtualScreen" ${SecVirtualDisplay}
!endif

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

  ; With the server installed on this computer: an agent that has no server
  ; yet joins it, with the server's own agent token (readable by
  ; administrators only, given on stdin).
  ${If} $ServerPort != ""
    StrCpy $FinishText "$(FinishServer)"
    ${If} $ShareChosen == 1
      SetShellVarContext all
      StrCpy $3 "$APPDATA\Lunaris\Server\server_token.txt"
      SetShellVarContext current
      nsExec::Exec '"$SYSDIR\cmd.exe" /c ""$INSTDIR\${EXE}" --system status | "$SYSDIR\findstr.exe" /C:"Server:          none" /C:"no config yet""'
      Pop $0
      ${If} $0 == 0
      ${AndIf} ${FileExists} "$3"
        DetailPrint "$(JoiningServer)"
        nsExec::Exec '"$SYSDIR\cmd.exe" /c ""$INSTDIR\${EXE}" --system set server-token - < "$3""'
        Pop $0
        nsExec::Exec '"$INSTDIR\${EXE}" --system set server ws://127.0.0.1:$ServerPort'
        Pop $1
        ${If} $0 == 0
        ${AndIf} $1 == 0
          nsExec::Exec 'net stop LunarisAgentService'
          Pop $0
          nsExec::Exec 'net start LunarisAgentService'
          Pop $0
        ${Else}
          DetailPrint "This computer did not join its server ($0, $1)"
        ${EndIf}
      ${EndIf}
    ${EndIf}
  ${ElseIf} $ShareChosen == 1
  ${AndIf} $HasCode != 1
  ${AndIf} ${SectionIsSelected} ${SecViewer}
    StrCpy $FinishText "$(FinishBoth)"
  ${EndIf}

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
  !insertmacro MUI_DESCRIPTION_TEXT ${SecViewer} "$(AboutViewer)"
  !insertmacro MUI_DESCRIPTION_TEXT ${SecShare} "$(AboutShare)"
  !insertmacro MUI_DESCRIPTION_TEXT ${SecHelper} "$(AboutHelper)"
!ifdef USBIP_SETUP
  !insertmacro MUI_DESCRIPTION_TEXT ${SecGameMouse} "$(AboutMouse)"
!endif
!ifdef VDD_DIR
  !insertmacro MUI_DESCRIPTION_TEXT ${SecVirtualDisplay} "$(AboutScreen)"
!endif
!ifdef SERVER_SETUP
  !insertmacro MUI_DESCRIPTION_TEXT ${SecServer} "$(AboutServer)"
!endif
!insertmacro MUI_FUNCTION_DESCRIPTION_END

; ---- What is ticked ------------------------------------------------------------
!macro Tick Section On
  ${If} ${On} == 1
    !insertmacro SelectSection ${Section}
  ${Else}
    !insertmacro UnselectSection ${Section}
  ${EndIf}
!macroend

; The parts: $R1 the app, $R2 sharing, $R3 its tray, $R4 the virtual screen,
; $R5 the server.
Function TickParts
  !insertmacro Tick ${SecViewer} $R1
  !insertmacro Tick ${SecShare} $R2
  !insertmacro Tick ${SecHelper} $R3
!ifdef VDD_DIR
  !insertmacro Tick ${SecVirtualDisplay} $R4
!endif
!ifdef SERVER_SETUP
  !insertmacro Tick ${SecServer} $R5
!endif
FunctionEnd

; $Purpose (not "custom") into the parts.
Function ApplyPurpose
  StrCpy $R1 0
  StrCpy $R2 0
  StrCpy $R5 0
  ${If} $Purpose == "both"
  ${OrIf} $Purpose == "control"
    StrCpy $R1 1
  ${EndIf}
  ${If} $Purpose == "both"
  ${OrIf} $Purpose == "share"
    StrCpy $R2 1
  ${EndIf}
  ${If} $Purpose == "server"
    StrCpy $R1 $ServerUse
    StrCpy $R2 $ServerUse
    StrCpy $R5 1
  ${EndIf}
  StrCpy $R3 $R2
  StrCpy $R4 $R2
  Call TickParts
FunctionEnd

; What is ticked at first, and which purpose the page shows.
Function ChooseDefaults
  nsExec::Exec 'sc query LunarisAgentService'
  Pop $0
  StrCpy $R2 0
  ${If} $0 == 0
    StrCpy $R2 1
  ${EndIf}
  ReadRegStr $R6 HKLM "Software\${APP}" "InstallDir"
  ReadRegDWORD $R7 HKLM "Software\${APP}" "Parts"
  StrCpy $R5 0
  ${If} $R7 == 1
    ReadRegDWORD $R1 HKLM "Software\${APP}" "Viewer"
    ReadRegDWORD $R3 HKLM "Software\${APP}" "Helper"
    ReadRegDWORD $R4 HKLM "Software\${APP}" "VirtualScreen"
    ; The server's one-line install: this computer is to be shared.
    ${If} ${Silent}
    ${AndIf} $Updating != 1
    ${AndIf} $R2 != 1
      StrCpy $R2 1
      StrCpy $R3 1
      StrCpy $R4 1
    ${EndIf}
  ${Else}
    ; Installed before the parts were kept, or not at all.
    StrCpy $R1 1
    ${If} ${Silent}
      StrCpy $R2 1
    ${EndIf}
    StrCpy $R3 $R2
    StrCpy $R4 $R2
  ${EndIf}

!ifdef USBIP_SETUP
  ; The game mouse's driver: only when it is asked for by name.
  !insertmacro UnselectSection ${SecGameMouse}
!endif

  ${If} $HasCode == 1
    StrCpy $R1 1
    StrCpy $R2 1
    StrCpy $R3 1
    StrCpy $R4 1
    StrCpy $Purpose "both"
    Call TickParts
    Return
  ${EndIf}
  ${If} $PurposeAsked != ""
    StrCpy $Purpose $PurposeAsked
    ${If} $PurposeAsked == "server-only"
      StrCpy $Purpose "server"
      StrCpy $ServerUse 0
    ${EndIf}
    Call ApplyPurpose
    Return
  ${EndIf}
  ${If} ${Silent}
    Call TickParts
    Return
  ${EndIf}

  ; With pages: the server that is here already counts too.
!ifdef SERVER_SETUP
  nsExec::Exec 'sc query LunarisServer'
  Pop $0
  ${If} $0 == 0
    StrCpy $R5 1
  ${EndIf}
!endif
  ${If} $R6 == ""
    ; New here.
    ${If} $R5 == 1
      StrCpy $Purpose "server"
    ${Else}
      StrCpy $Purpose "both"
    ${EndIf}
    Call ApplyPurpose
    Return
  ${EndIf}
  StrCpy $Purpose "custom"
  ${If} $R2 == $R3
  ${AndIf} $R2 == $R4
    ${Select} "$R1$R2$R5"
      ${Case} "110"
        StrCpy $Purpose "both"
      ${Case} "100"
        StrCpy $Purpose "control"
      ${Case} "010"
        StrCpy $Purpose "share"
      ${Case} "111"
        StrCpy $Purpose "server"
      ${Case} "001"
        StrCpy $Purpose "server"
        StrCpy $ServerUse 0
    ${EndSelect}
  ${EndIf}
  Call TickParts
FunctionEnd

; Sharing that is on and would end: asked first.
Function AskUnshare
  ${IfNot} ${SectionIsSelected} ${SecShare}
    nsExec::Exec 'sc query LunarisAgentService'
    Pop $0
    ${If} $0 == 0
      MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "$(PurposeUnshare)" /SD IDYES IDYES +2
        Abort
    ${EndIf}
  ${EndIf}
FunctionEnd

Function PurposeLeave
  Call PurposeRead
  ${If} $Purpose != "custom"
    Call ApplyPurpose
    Call AskUnshare
  ${EndIf}
FunctionEnd

Function ComponentsLeave
  ${IfNot} ${SectionIsSelected} ${SecViewer}
  ${AndIfNot} ${SectionIsSelected} ${SecShare}
!ifdef SERVER_SETUP
  ${AndIfNot} ${SectionIsSelected} ${SecServer}
!endif
    MessageBox MB_OK|MB_ICONINFORMATION "$(NeedPart)"
    Abort
  ${EndIf}
  Call AskUnshare
FunctionEnd

; ---- The last page -------------------------------------------------------------
!macro HideFinish Box
  ${NSD_Uncheck} ${Box}
  ShowWindow ${Box} ${SW_HIDE}
!macroend

Function FinishShow
  ; Nothing to open: added by a link, or neither the app nor the tray.
  ${If} $HasCode == 1
    !insertmacro HideFinish $mui.FinishPage.Run
  ${ElseIfNot} ${SectionIsSelected} ${SecViewer}
  ${AndIfNot} ${SectionIsSelected} ${SecHelper}
    !insertmacro HideFinish $mui.FinishPage.Run
  ${EndIf}
  ; A new server: its administrator first, the app after that. One that has
  ; accounts has no code any more.
  ${If} $ServerPort != ""
  ${AndIf} ${FileExists} "$ServerCodeFile"
    ${NSD_Uncheck} $mui.FinishPage.Run
  ${Else}
    !insertmacro HideFinish $mui.FinishPage.ShowReadme
  ${EndIf}
FunctionEnd

; Through Explorer: as the person at the desktop, not elevated.
Function OpenLunaris
  ${If} ${SectionIsSelected} ${SecViewer}
    Exec '"$WINDIR\explorer.exe" "$INSTDIR\${CLIENT}"'
  ${Else}
    SetShellVarContext all
    Exec '"$WINDIR\explorer.exe" "$SMPROGRAMS\${APP}\${APP}.lnk"'
    SetShellVarContext current
  ${EndIf}
FunctionEnd

; The server's web page. A new server's opens with its one-time setup code
; after the "#" (web/src/setup.ts), so that nobody has to copy it: only
; administrators can read the file, as this installer does. Through
; Explorer: in the person's own browser, not elevated.
Function OpenServerSetup
  Push $0
  Push $1
  Push $2
  StrCpy $1 ""
  ClearErrors
  FileOpen $0 "$ServerCodeFile" r
  ${IfNot} ${Errors}
    FileRead $0 $1
    FileClose $0
    ; Without the line's end.
    ${Do}
      StrCpy $2 $1 1 -1
      ${If} $2 != "$\r"
      ${AndIf} $2 != "$\n"
      ${AndIf} $2 != " "
        ${Break}
      ${EndIf}
      StrCpy $1 $1 -1
    ${Loop}
  ${EndIf}
  ${If} $1 != ""
    StrCpy $1 "#setup-$1"
  ${EndIf}
  Exec '"$WINDIR\explorer.exe" "http://localhost:$ServerPort/$1"'
  Pop $2
  Pop $1
  Pop $0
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
