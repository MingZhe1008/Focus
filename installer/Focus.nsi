; Focus per-user Windows x64 setup. Compile via build.ps1 with Unicode NSIS.
Unicode true
ManifestDPIAware true
RequestExecutionLevel user
SetCompressor /SOLID lzma
CRCCheck force
AutoCloseWindow true
ShowInstDetails nevershow
ShowUninstDetails nevershow
!include "MUI2.nsh"
!include "nsDialogs.nsh"
!include "WinVer.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"
!include "Win\COM.nsh"
!define WEBVIEWKEY "SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
!ifdef TESTROOT
    ; Test builds never target production files, shell folders or ARP keys.
    !define APPDIR "${TESTROOT}\程序"
    !define MENU_DIR "${TESTROOT}\开始菜单"
    !define DESK_DIR "${TESTROOT}\桌面"
    !define UNKEY "Software\FocusSetupTests-${TESTID}"
!else
    !define APPDIR "$LOCALAPPDATA\Programs\Focus"
    !define MENU_DIR "$SMPROGRAMS"
    !define DESK_DIR "$DESKTOP"
    !define UNKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\FocusSearch.Rust"
!endif
!define LINK_NAME "Focus.lnk"
!define LINK_DESCRIPTION "Focus 本地文件搜索"

Name "Focus"
Caption "安装 Focus"
UninstallCaption "卸载 Focus"
BrandingText "Focus  ${VERSION}"
OutFile "${DESTINATION}"
; An explicit /D= is already assigned to $INSTDIR by NSIS before .onInit.
InstallDir ""
VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=2052 "ProductName" "Focus"
VIAddVersionKey /LANG=2052 "FileDescription" "Focus 安装程序"
VIAddVersionKey /LANG=2052 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=2052 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=2052 "LegalCopyright" "Focus"

!define MUI_ICON "..\ui\focus.ico"
!define MUI_UNICON "..\ui\focus.ico"
!define MUI_ABORTWARNING
!define MUI_UNCONFIRMPAGE_TEXT_TOP "卸载将移除 Focus 程序和快捷方式。你的索引、收藏和偏好设置将保留在此电脑上。"
Page custom Options OptionsLeave
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"

Var DesktopOption
Var RunOption
Var DesktopState
Var RunState
Var SetupIcon
Var PathEdit
Var BrowseButton
Var Requested
Var PreviousDir
Var PreviousShortcut
Var LinkPath
Var PreviousOwned
Var PreviousCreated
Var CreatedDir
Var PathError
Var PathCode

!macro StopWith reason code
    MessageBox MB_OK|MB_ICONEXCLAMATION "${reason}" /SD IDOK
    SetErrorLevel ${code}
    Quit
!macroend
Var BusyFile

; WM_CLOSE follows the same cleanup path as clicking Focus's close button.
; The class suffix varies with the profile. Never close by name alone.
Function RequestFocusExit
    ${If} $PreviousOwned != 1
    ${OrIf} $PreviousDir != $INSTDIR
        Return
    ${EndIf}
    System::Call 'user32::FindWindowExW(p 0, p 0, p 0, w "Focus") p.r0'
    ${While} $0 P<> 0
        StrCpy $1 $0
        ; Fetch the next handle before the current one can close.
        System::Call 'user32::FindWindowExW(p 0, p r1, p 0, w "Focus") p.r0'
        System::Call 'user32::GetClassNameW(p r1, w .r2, i 128) i.r3'
        StrCpy $2 $2 24
        ${If} $3 > 24
        ${AndIf} $2 == "Focus.Search.Desktop.v3."
            System::Call 'user32::GetWindowThreadProcessId(p r1, *i .r2) i.r3'
            ${If} $3 != 0
                ; PROCESS_QUERY_LIMITED_INFORMATION, no terminate rights.
                System::Call 'kernel32::OpenProcess(i 0x1000, i 0, i r2) p.r3'
                ${If} $3 P<> 0
                    System::Call 'kernel32::QueryFullProcessImageNameW(p r3, i 0, w .r4, *i ${NSIS_MAX_STRLEN}) i.r5'
                    System::Call 'kernel32::CloseHandle(p r3)'
                    ${If} $5 != 0
                    ${AndIf} $4 == "$PreviousDir\Focus.exe"
                        System::Call 'user32::GetWindowThreadProcessId(p r1, *i .r4) i.r5'
                        ${If} $5 != 0
                        ${AndIf} $4 == $2
                            System::Call 'user32::PostMessageW(p r1, i ${WM_CLOSE}, p 0, p 0)'
                        ${EndIf}
                    ${EndIf}
                ${EndIf}
            ${EndIf}
        ${EndIf}
    ${EndWhile}
FunctionEnd

; Check every file again after waiting, before replacing any of them.
!macro CheckWritable filename
    ${If} ${FileExists} "$INSTDIR\${filename}"
        System::Call 'kernel32::CreateFileW(w "$INSTDIR\${filename}", i 0x40000000, i 0, p 0, i 3, i 0x80, p 0) p.r0'
        ${If} $0 == -1
            StrCpy $BusyFile "$INSTDIR\${filename}"
            Return
        ${EndIf}
        System::Call 'kernel32::CloseHandle(p r0)'
    ${EndIf}
!macroend

Function CheckFiles
    StrCpy $BusyFile ""
    !insertmacro CheckWritable "Focus.exe"
    !insertmacro CheckWritable "WebView2Loader.dll"
    !insertmacro CheckWritable "THIRD-PARTY-NOTICES.txt"
    !insertmacro CheckWritable "Uninstall-Focus.exe"
FunctionEnd

Function PrepareUpgrade
    retry:
    Call CheckFiles
    ${If} $BusyFile == ""
        Return
    ${EndIf}
    ${If} $BusyFile == "$INSTDIR\Focus.exe"
    ${OrIf} $BusyFile == "$INSTDIR\WebView2Loader.dll"
        Call RequestFocusExit
    ${EndIf}
    StrCpy $8 60
    ${Do}
        Sleep 100
        Call CheckFiles
        ${If} $BusyFile == ""
            Return
        ${EndIf}
        IntOp $8 $8 - 1
        ; A program still starting at the first check may now have a window.
        ${If} $8 == 50
        ${AndIf} $BusyFile == "$INSTDIR\Focus.exe"
            Call RequestFocusExit
        ${EndIf}
    ${LoopWhile} $8 > 0
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "暂时无法更新以下文件：$\r$\n$BusyFile$\r$\n$\r$\n请关闭占用该文件的程序，或检查写入权限，然后点击“重试”继续安装。" /SD IDCANCEL IDRETRY retry
    SetErrorLevel 32
    Quit
FunctionEnd

Function un.CheckFiles
    StrCpy $BusyFile ""
    !insertmacro CheckWritable "Focus.exe"
    !insertmacro CheckWritable "WebView2Loader.dll"
    !insertmacro CheckWritable "THIRD-PARTY-NOTICES.txt"
FunctionEnd

Function .onInit
    SetShellVarContext current
    ${IfNot} ${RunningX64}
    ${OrIfNot} ${AtLeastWin10}
        !insertmacro StopWith "请使用 64 位 Windows 10 或更新的系统。" 50
    ${EndIf}
    ; WebView2 Runtime uses the 32-bit EdgeUpdate registry view.
    SetRegView 32
    ReadRegStr $0 HKLM "${WEBVIEWKEY}" "pv"
    ${If} $0 == ""
    ${OrIf} $0 == "0.0.0.0"
        ReadRegStr $0 HKCU "${WEBVIEWKEY}" "pv"
        ${If} $0 == ""
        ${OrIf} $0 == "0.0.0.0"
            MessageBox MB_YESNO|MB_ICONQUESTION "需要先安装 Microsoft Edge WebView2 运行时。是否打开微软官方下载页？安装运行时后请再次启动此安装包。" /SD IDNO IDNO missing
            ExecShell "open" "https://developer.microsoft.com/microsoft-edge/webview2/#download"
            missing:
            SetErrorLevel 1150
            Quit
        ${EndIf}
    ${EndIf}
    SetRegView 64
    StrCpy $RunState 0
    StrCpy $DesktopState 1
    StrCpy $PreviousOwned 0
    StrCpy $PreviousCreated 0
    ReadRegStr $PreviousDir HKCU "${UNKEY}" "InstallLocation"
    ${If} $PreviousDir != ""
        ReadRegStr $0 HKCU "${UNKEY}" "UninstallString"
        ${If} $0 != '$\"$PreviousDir\Uninstall-Focus.exe$\"'
            StrCpy $PreviousDir ""
        ${EndIf}
    ${EndIf}
    !ifdef TESTROOT
        ${If} $PreviousDir != ""
            StrLen $0 "${TESTROOT}\"
            StrCpy $1 $PreviousDir $0
            StrCmp $1 "${TESTROOT}\" +2
            StrCpy $PreviousDir ""
        ${EndIf}
    !endif
    ${If} $PreviousDir != ""
        ; Releases before 0.3.4 tracked creation flags but not the filename.
        ReadRegStr $PreviousShortcut HKCU "${UNKEY}" "ShortcutName"
        ReadRegDWORD $0 HKCU "${UNKEY}" "DesktopLink"
        ${If} $0 == 0
            StrCpy $DesktopState 0
        ${EndIf}
        ReadRegDWORD $0 HKCU "${UNKEY}" "CreatedDir"
        ${If} $0 == 1
            StrCpy $PreviousCreated 1
        ${EndIf}
        ; Only retire a registered, matching program and uninstaller after a move.
        ClearErrors
        GetDLLVersion "$PreviousDir\Focus.exe" $0 $1
        GetDLLVersion "$PreviousDir\Uninstall-Focus.exe" $2 $3
        ${IfNot} ${Errors}
        ${AndIf} $0 == $2
        ${AndIf} $1 == $3
            StrCpy $PreviousOwned 1
        ${EndIf}
    ${EndIf}
    ${If} $INSTDIR == ""
        ${If} $PreviousDir != ""
            StrCpy $INSTDIR "$PreviousDir"
        ${Else}
            StrCpy $INSTDIR "${APPDIR}"
        ${EndIf}
    ${EndIf}
    StrCpy $Requested "$INSTDIR"
    ; NSIS can discard an invalid /D= before .onInit. Validate the actual
    ; argument, so a bad path cannot silently install into the default folder.
    System::Call 'kernel32::GetCommandLineW() p.r0'
    System::Call 'shlwapi::StrStrW(p r0, w " /D=") p.r1'
    ${If} $1 != 0
        IntOp $1 $1 + 8
        System::Call 'kernel32::lstrcpynW(w .r2, p r1, i ${NSIS_MAX_STRLEN}) p'
        StrCpy $Requested "$2"
    ${EndIf}
FunctionEnd

Function BrowseFolder
    Pop $0
    ${NSD_GetText} $PathEdit $0
    nsDialogs::SelectFolderDialog "选择 Focus 安装位置" "$0"
    Pop $0
    ${If} $0 != "error"
    ${AndIf} $0 != ""
        ; Browsing selects a parent. Keep an existing Focus leaf (case
        ; insensitive), including when the picker returns a trailing slash.
        StrCpy $1 $0 1 -1
        ${If} $1 == "\"
            StrCpy $0 $0 -1
        ${EndIf}
        StrCpy $1 $0 6 -6
        ${If} $1 != "\Focus"
            StrCpy $0 "$0\Focus"
        ${EndIf}
        ${NSD_SetText} $PathEdit "$0"
        SendMessage $PathEdit ${EM_SETSEL} -1 -1
    ${EndIf}
FunctionEnd

; Shared by the installer page and silent mode. Check the final directory
; before extracting any program files, including when the field was edited.
Function ValidateDestination
    StrCpy $PathCode 87
    StrCpy $PathError "请输入完整的安装目录，例如 D:\应用\Focus。"
    StrCpy $0 $Requested 2 1
    StrCpy $1 $Requested 2
    ${If} $0 != ":\"
    ${AndIf} $1 != "\\"
        Return
    ${EndIf}
    StrCpy $0 $Requested 4
    ${If} $0 == "\\?\"
    ${OrIf} $0 == "\\.\"
        Return
    ${EndIf}
    StrLen $0 "$Requested"
    ${If} $0 > 235
        StrCpy $PathError "目录过长，请选择较短的路径。"
        Return
    ${EndIf}
    ; Prevent silent path truncation or wildcard expansion by the installer.
    StrCpy $0 $Requested
    System::Call 'shlwapi::StrPBrkW(w r0, w "<>|?*") p.r1'
    ${If} $1 != 0
        Return
    ${EndIf}
    StrCpy $0 $Requested "" 2
    System::Call 'shlwapi::StrChrW(w r0, i 58) p.r1'
    ${If} $1 != 0
        Return
    ${EndIf}
    StrCpy $0 $Requested
    System::Call 'shlwapi::StrChrW(w r0, i 34) p.r1'
    ${If} $1 != 0
        Return
    ${EndIf}
    ; Win32 canonicalizes folders that do not exist yet, unlike the NSIS instruction.
    System::Call 'kernel32::GetFullPathNameW(w r0, i ${NSIS_MAX_STRLEN}, w .r2, p 0) i.r1'
    ${If} $1 == 0
    ${OrIf} $1 > 235
        Return
    ${EndIf}
    StrCpy $0 $2
    System::Call 'shlwapi::PathIsRootW(w r0) i.r1'
    ${If} $1 != 0
        StrCpy $PathError "请选择磁盘下的文件夹，例如 D:\Focus。"
        Return
    ${EndIf}
    StrCpy $1 $0 1 -1
    ${If} $1 == "\"
        StrCpy $0 $0 -1
    ${EndIf}
    System::Call 'kernel32::GetFileAttributesW(w r0) i.r1'
    ${If} $1 != -1
        IntOp $1 $1 & 0x10
        ${If} $1 == 0
            StrCpy $PathCode 5
            StrCpy $PathError "该位置已有同名文件。请选择文件夹或输入新的目录名称。"
            Return
        ${EndIf}
    ${EndIf}
    StrCpy $INSTDIR "$0"
    ${If} $INSTDIR != $0
        Return
    ${EndIf}
    !ifdef TESTROOT
        StrLen $0 "${TESTROOT}\"
        StrCpy $1 $INSTDIR $0
        ${If} $1 != "${TESTROOT}\"
            Return
        ${EndIf}
    !endif
    StrCpy $CreatedDir 0
    ${If} $INSTDIR == $PreviousDir
        StrCpy $CreatedDir $PreviousCreated
    ${ElseIf} ${FileExists} "$INSTDIR\Focus.exe"
    ${OrIf} ${FileExists} "$INSTDIR\WebView2Loader.dll"
    ${OrIf} ${FileExists} "$INSTDIR\THIRD-PARTY-NOTICES.txt"
    ${OrIf} ${FileExists} "$INSTDIR\Uninstall-Focus.exe"
        StrCpy $PathCode 80
        StrCpy $PathError "此目录有同名文件，请选择其他文件夹，以免覆盖现有文件。"
        Return
    ${EndIf}
    StrCpy $PathCode 5
    StrCpy $PathError "无法写入该位置，请选择当前用户有写入权限的文件夹。"
    IfFileExists "$INSTDIR\*.*" exists
    ClearErrors
    CreateDirectory "$INSTDIR"
    IfErrors invalid
    StrCpy $CreatedDir 1
    exists:
    ClearErrors
    GetTempFileName $0 "$INSTDIR"
    IfErrors invalid
    Delete "$0"
    IfErrors invalid
    StrCpy $PathError ""
    StrCpy $PathCode 0
    invalid:
FunctionEnd

Function Options
    !insertmacro MUI_HEADER_TEXT "安装 Focus" "Windows 本地文件搜索"
    nsDialogs::Create 1018
    Pop $0
    ${If} $0 == error
        Abort
    ${EndIf}
    ${NSD_CreateIcon} 0 3u 26u 26u ""
    Pop $0
    ${NSD_SetIconFromInstaller} $0 $SetupIcon
    ${NSD_CreateLabel} 34u 1u 242u 15u "Focus  ${VERSION}"
    Pop $0
    CreateFont $1 "Microsoft YaHei UI" 11 600
    SendMessage $0 ${WM_SETFONT} $1 1
    ${NSD_CreateLabel} 34u 18u 255u 12u "仅为当前用户安装，添加到开始菜单。"
    Pop $0
    ${NSD_CreateLabel} 0 41u 100% 11u "安装位置"
    Pop $0
    ${NSD_CreateDirRequest} 0 54u -52u 14u "$Requested"
    Pop $PathEdit
    ${NSD_CreateBrowseButton} -48u 53u 48u 16u "浏览…"
    Pop $BrowseButton
    ${NSD_OnClick} $BrowseButton BrowseFolder
    ${If} $PreviousDir == ""
        ${NSD_CreateLabel} 0 73u 100% 12u "浏览选择后自动补全 Focus 文件夹，也可手动编辑完整路径。"
    ${Else}
        ${NSD_CreateLabel} 0 73u 100% 12u "升级时会自动关闭旧版 Focus，保留索引、收藏和设置。"
    ${EndIf}
    Pop $0
    ${NSD_CreateCheckbox} 0 91u 100% 13u "创建桌面快捷方式"
    Pop $DesktopOption
    ${NSD_SetState} $DesktopOption $DesktopState
    ${NSD_CreateCheckbox} 0 108u 100% 13u "安装完成后启动 Focus"
    Pop $RunOption
    ${NSD_Check} $RunOption
    nsDialogs::Show
    ${NSD_FreeIcon} $SetupIcon
FunctionEnd

Function OptionsLeave
    ${NSD_GetText} $PathEdit $Requested
    Call ValidateDestination
    ${If} $PathCode != 0
        MessageBox MB_OK|MB_ICONEXCLAMATION "$PathError"
        SendMessage $HWNDPARENT ${WM_NEXTDLGCTL} $PathEdit 1
        Abort
    ${EndIf}
    ${NSD_GetState} $DesktopOption $DesktopState
    ${NSD_GetState} $RunOption $RunState
FunctionEnd

; A registry flag alone cannot identify a link after the user replaces it.
; Inspect the stored path without resolving, following, or launching the target.
!macro DefineRemoveShortcut prefix
Function ${prefix}RemoveShortcut
    ${IfNot} ${FileExists} "$LinkPath"
        Return
    ${EndIf}
    !insertmacro ComHlpr_CreateInProcInstance ${CLSID_ShellLink} ${IID_IShellLink} r0 ""
    ${If} $0 P= 0
        Return
    ${EndIf}
    ${IUnknown::QueryInterface} $0 '("${IID_IPersistFile}",.r1)'
    ${If} $1 P<> 0
        ${IPersistFile::Load} $1 '("$LinkPath",${STGM_READ}).r2'
        ${IUnknown::Release} $1 ""
        ${If} $2 == 0
            ${IShellLink::GetPath} $0 '(.r3,${NSIS_MAX_STRLEN},0,4).r4'
            ${IShellLink::GetDescription} $0 '(.r5,${NSIS_MAX_STRLEN}).r6'
            ${IShellLink::GetArguments} $0 '(.r7,${NSIS_MAX_STRLEN}).r8'
            ${If} $4 == 0
            ${AndIf} $6 == 0
            ${AndIf} $8 == 0
            ${AndIf} $3 == "$PreviousDir\Focus.exe"
            ${AndIf} $5 == "${LINK_DESCRIPTION}"
            ${AndIf} $7 == ""
                ClearErrors
                Delete "$LinkPath"
                ${IfNot} ${Errors}
                    ; Let Explorer retire the old shortcut before reusing its target.
                    System::Call 'shell32::SHChangeNotify(i 0x4, i 0x1005, w "$LinkPath", p 0)'
                ${EndIf}
            ${EndIf}
        ${EndIf}
    ${EndIf}
    ${IUnknown::Release} $0 ""
FunctionEnd
!macroend
!insertmacro DefineRemoveShortcut ""
!insertmacro DefineRemoveShortcut "un."

!macro RemoveRegisteredLink prefix folder flag
    ReadRegDWORD $0 HKCU "${UNKEY}" "${flag}"
    ${If} $0 == 1
    ${AndIf} $PreviousDir != ""
        ${If} $PreviousShortcut == "${LINK_NAME}"
            StrCpy $LinkPath "${folder}\${LINK_NAME}"
            Call ${prefix}RemoveShortcut
        ${ElseIf} $PreviousShortcut == ""
            StrCpy $LinkPath "${folder}\Focus 搜索.lnk"
            Call ${prefix}RemoveShortcut
        ${EndIf}
    ${EndIf}
!macroend

!macro Link folder flag enabled
    !insertmacro RemoveRegisteredLink "" "${folder}" "${flag}"
    WriteRegDWORD HKCU "${UNKEY}" "${flag}" 0
    StrCpy $LinkPath "${folder}\${LINK_NAME}"
    ${If} ${enabled} == 1
    ${AndIfNot} ${FileExists} "$LinkPath"
        ClearErrors
        CreateShortCut "$LinkPath" "$INSTDIR\Focus.exe" "" "$INSTDIR\Focus.exe" 0 SW_SHOWNORMAL "" "${LINK_DESCRIPTION}"
        ${IfNot} ${Errors}
            WriteRegDWORD HKCU "${UNKEY}" "${flag}" 1
            System::Call 'shell32::SHChangeNotify(i 0x2, i 0x1005, w "$LinkPath", p 0)'
        ${EndIf}
    ${EndIf}
!macroend

Section "Focus"
    ${If} ${Silent}
        Call ValidateDestination
        ${If} $PathCode != 0
            SetErrorLevel $PathCode
            Quit
        ${EndIf}
    ${EndIf}
    ${If} $PreviousOwned == 1
    ${AndIf} $PreviousDir != $INSTDIR
        StrCpy $R9 $INSTDIR
        StrCpy $INSTDIR $PreviousDir
        Call PrepareUpgrade
        StrCpy $INSTDIR $R9
    ${EndIf}
    Call PrepareUpgrade
    ClearErrors
    SetOutPath "$INSTDIR"
    ${If} ${Errors}
        !insertmacro StopWith "无法进入安装目录，请检查目录的访问权限。" 5
    ${EndIf}
    SetOverwrite on
    File "..\dist\Focus.exe"
    File "..\dist\WebView2Loader.dll"
    File "..\dist\THIRD-PARTY-NOTICES.txt"
    ClearErrors
    WriteUninstaller "$INSTDIR\Uninstall-Focus.exe"
    ${If} ${Errors}
        !insertmacro StopWith "无法写入卸载程序，请检查安装目录的访问权限。" 5
    ${EndIf}
    WriteRegDWORD HKCU "${UNKEY}" "CreatedDir" $CreatedDir
    WriteRegStr HKCU "${UNKEY}" "DisplayName" "Focus"
    WriteRegStr HKCU "${UNKEY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${UNKEY}" "DisplayIcon" "$INSTDIR\Focus.exe,0"
    WriteRegStr HKCU "${UNKEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNKEY}" "UninstallString" '$\"$INSTDIR\Uninstall-Focus.exe$\"'
    WriteRegStr HKCU "${UNKEY}" "QuietUninstallString" '$\"$INSTDIR\Uninstall-Focus.exe$\" /S'
    WriteRegDWORD HKCU "${UNKEY}" "NoModify" 1
    WriteRegDWORD HKCU "${UNKEY}" "NoRepair" 1
    WriteRegDWORD HKCU "${UNKEY}" "EstimatedSize" ${SIZE_KB}
    ${If} ${Errors}
        !insertmacro StopWith "无法注册当前用户的卸载信息。" 5
    ${EndIf}
    !ifdef TESTROOT
        CreateDirectory "${TESTROOT}\开始菜单"
        CreateDirectory "${TESTROOT}\桌面"
    !endif
    ; Refresh this installation and its shortcuts without flushing unrelated icons.
    System::Call 'shell32::SHChangeNotify(i 0x2000, i 5, w "$INSTDIR\Focus.exe", p 0)'
    !insertmacro Link "${MENU_DIR}" "StartLink" 1
    !insertmacro Link "${DESK_DIR}" "DesktopLink" $DesktopState
    WriteRegStr HKCU "${UNKEY}" "ShortcutName" "${LINK_NAME}"
    ; Do not touch other files, including user data, in the previous folder.
    ${If} $PreviousOwned == 1
    ${AndIf} $PreviousDir != $INSTDIR
        Delete "$PreviousDir\Focus.exe"
        Delete "$PreviousDir\WebView2Loader.dll"
        Delete "$PreviousDir\THIRD-PARTY-NOTICES.txt"
        Delete "$PreviousDir\Uninstall-Focus.exe"
        ${If} $PreviousCreated == 1
            RMDir "$PreviousDir"
        ${EndIf}
    ${EndIf}
SectionEnd

Function .onInstSuccess
    ${IfNot} ${Silent}
    ${AndIf} $RunState == 1
        Exec '"$INSTDIR\Focus.exe"'
    ${EndIf}
FunctionEnd

Section "Uninstall"
    SetShellVarContext current
    SetRegView 64
    ReadRegStr $0 HKCU "${UNKEY}" "InstallLocation"
    ReadRegStr $1 HKCU "${UNKEY}" "UninstallString"
    ${If} $0 == ""
    ${OrIf} $0 != $INSTDIR
    ${OrIf} $1 != '$\"$INSTDIR\Uninstall-Focus.exe$\"'
        !insertmacro StopWith "当前目录与注册的安装位置不符，卸载已停止。" 3
    ${EndIf}
    Call un.CheckFiles
    ${If} $BusyFile != ""
        !insertmacro StopWith "目录中的文件正在使用或无法写入。请退出此目录中的 Focus 后重试。" 32
    ${EndIf}
    SetOutPath "$TEMP"
    Delete "$INSTDIR\Focus.exe"
    Delete "$INSTDIR\WebView2Loader.dll"
    Delete "$INSTDIR\THIRD-PARTY-NOTICES.txt"
    ${If} ${FileExists} "$INSTDIR\Focus.exe"
    ${OrIf} ${FileExists} "$INSTDIR\WebView2Loader.dll"
    ${OrIf} ${FileExists} "$INSTDIR\THIRD-PARTY-NOTICES.txt"
        !insertmacro StopWith "部分程序文件暂时无法移除，请退出 Focus 后重试。" 32
    ${EndIf}
    StrCpy $PreviousDir $INSTDIR
    ReadRegStr $PreviousShortcut HKCU "${UNKEY}" "ShortcutName"
    !insertmacro RemoveRegisteredLink "un." "${MENU_DIR}" "StartLink"
    !insertmacro RemoveRegisteredLink "un." "${DESK_DIR}" "DesktopLink"
    ReadRegDWORD $PreviousCreated HKCU "${UNKEY}" "CreatedDir"
    DeleteRegKey HKCU "${UNKEY}"
    Delete "$INSTDIR\Uninstall-Focus.exe"
    ${If} $PreviousCreated == 1
        RMDir "$INSTDIR"
    ${EndIf}
SectionEnd

