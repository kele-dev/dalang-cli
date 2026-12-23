; Installer hooks for the Mandor setup program (Tauri NSIS bundle).
;
; Tauri's installer always adds a Start menu entry, but it only puts a desktop
; shortcut on the desktop when the box on the last page stays ticked. People who
; click past that page are left with no icon they can see, so the setup program
; now always makes the desktop shortcut too. Installing with /NS still makes no
; shortcuts at all, as before.

!macro NSIS_HOOK_POSTINSTALL
  ${If} $NoShortcutMode <> 1
    Call CreateOrUpdateDesktopShortcut
  ${EndIf}
!macroend
