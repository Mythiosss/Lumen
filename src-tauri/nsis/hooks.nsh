; Wording for Lumen's installer pages. This file is included before the pages are declared,
; so the defines below are picked up by the stock Tauri pages. No pages are added.
!define MUI_WELCOMEPAGE_TITLE "Welcome to Lumen"
!define MUI_WELCOMEPAGE_TEXT "Lumen is a desktop AI chat app that uses your own API keys.$\r$\n$\r$\nSetup installs it for your user account only. No administrator rights are needed.$\r$\n$\r$\nIf Lumen is already installed, Setup upgrades it and keeps your chats, settings and API keys.$\r$\n$\r$\nClick Next to continue."
!define MUI_UNCONFIRMPAGE_TEXT_TOP "Lumen will be removed from this computer. Your chats, settings and attached files are kept unless you tick the box below. API keys are stored in Windows Credential Manager and are never removed by the uninstaller."

!macro NSIS_HOOK_PREFINISHPAGE
  !define MUI_FINISHPAGE_TITLE "Lumen is installed"
  !define MUI_FINISHPAGE_TEXT "Lumen is ready. Add your first API key under Settings, Connections."
  !define MUI_FINISHPAGE_RUN_TEXT "Launch Lumen"
!macroend
