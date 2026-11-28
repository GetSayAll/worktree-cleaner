; A silent uninstall cannot show Tauri's "delete app data" checkbox. This hook
; gives silent uninstalls, including the Microsoft Store's, a clean result;
; an interactive uninstall keeps the checkbox and its choice.
;
; The hook removes only this application's own data. It does not run during an
; update: the updater passes /UPDATE, and the installer and uninstaller both
; track that flag.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} ${Silent}
  ${AndIf} $UpdateMode <> 1
    RMDir /r "$LOCALAPPDATA\Worktree Cleaner"
    RMDir /r "$LOCALAPPDATA\com.getsayall.worktree-cleaner"
    RMDir /r "$APPDATA\com.getsayall.worktree-cleaner"
    DeleteRegKey HKCU "Software\GetSayAll\Worktree Cleaner"
    DeleteRegKey /ifempty HKCU "Software\GetSayAll"
  ${EndIf}
!macroend
