## Dictator for Windows and Linux — beta 0.5.1

This beta brings the Windows and Linux builds in line with Dictator 0.5.1 for macOS.

- **Transcribe file…** — pick an audio or video file and get the text next to it as txt, md, srt, vtt or json. Long files are processed as a stream. Also from the command line: `dictator --transcribe FILE --format srt`.
- **File language** — "Auto" picks the language among the models you have downloaded, or choose one yourself. Your dictation language is not affected.
- **Punctuation** — presets and individual switches, applied to both dictation and files.
- **Compact menu** — settings moved into a submenu.
- **Updates** — the app now checks for new versions by itself and offers to install them. Every update is verified against a signature before it is used. Turn it off in Settings → "Check automatically".

How an update is installed:

- Windows (setup.exe): downloads, verifies, installs over the current copy and restarts.
- Linux AppImage: replaces the file and offers a restart.
- Linux .deb: saves the verified package to Downloads and opens the system installer.
- Windows portable zip: shows a link to the release page.

If you have the first beta (0.4.3), install this one by hand once — it had no updater yet.

Still a beta: tested by automated checks, not yet on many real desktops. Please [tell us how it works](https://github.com/itndot/dictator/issues).
