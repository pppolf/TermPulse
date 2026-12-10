!macro NSIS_HOOK_POSTINSTALL
  ; Notify Windows Explorer to flush and reload its shell icon cache so
  ; desktop, Start Menu, and taskbar shortcuts immediately show updated icons after upgrades.
  System::Call 'shell32.dll::SHChangeNotify(i, i, i, i) v (0x08000000, 0x1000, 0, 0)'
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  System::Call 'shell32.dll::SHChangeNotify(i, i, i, i) v (0x08000000, 0x1000, 0, 0)'
!macroend
