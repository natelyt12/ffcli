!macro NSIS_HOOK_POSTINSTALL
  nsExec::ExecToLog 'powershell.exe -NoProfile -NonInteractive -WindowStyle Hidden -Command "\
    $$inst = \"$INSTDIR\".TrimEnd(\"\\\"); \
    $$key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey(\"Environment\", $$true); \
    if ($$key) { \
      $$raw = $$key.GetValue(\"Path\", \"\", [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames); \
      $$parts = @($$raw -split \";\" | Where-Object { $$_ -and $$_.Trim() -ne \"\" }); \
      if ($$parts -notcontains $$inst) { \
        $$next = ($$parts + $$inst) -join \";\"; \
        $$key.SetValue(\"Path\", $$next, [Microsoft.Win32.RegistryValueKind]::ExpandString); \
      } \
      $$key.Close(); \
    }"'
  System::Call 'user32::SendMessageTimeoutW(p 0xffff, i 0x001A, p 0, w "Environment", i 0x0002, i 5000, *p .r0)'
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  nsExec::ExecToLog 'powershell.exe -NoProfile -NonInteractive -WindowStyle Hidden -Command "\
    $$inst = \"$INSTDIR\".TrimEnd(\"\\\"); \
    $$key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey(\"Environment\", $$true); \
    if ($$key) { \
      $$raw = $$key.GetValue(\"Path\", \"\", [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames); \
      $$parts = @($$raw -split \";\" | Where-Object { $$_ -and $$_.Trim() -ne \"\" -and $$_.TrimEnd(\"\\\") -ine $$inst }); \
      $$next = $$parts -join \";\"; \
      $$key.SetValue(\"Path\", $$next, [Microsoft.Win32.RegistryValueKind]::ExpandString); \
      $$key.Close(); \
    }"'
  System::Call 'user32::SendMessageTimeoutW(p 0xffff, i 0x001A, p 0, w "Environment", i 0x0002, i 5000, *p .r0)'
!macroend
