# Mod manager and safety scan

A mod is a program (a `.dll`) that runs inside the game with the game's rights. A bad one can do real harm, so POI looks inside mods before adding them. Open the **Mods** tab.

## What you can do

- **Add a mod…** Choose a `.dll` or a `.zip`. POI reads it first.
  - *Dangerous*: nothing is installed, and POI shows why.
  - *Check before using*: POI shows what it found and asks before installing.
  - *No warning signs* or *Verified*: it is installed into the mods folder. It is active the next time you play.
  - From a zip, only `.dll` files are taken. Anything else in the zip is skipped and listed. The game must be closed.
- **Scan all** checks every installed mod again. The badge on each mod row shows the result. Open an entry to read the reasons.
- **Antivirus check** asks the antivirus already on your computer for a second opinion: Microsoft Defender on Windows, ClamAV on Linux if it is installed. Nothing is uploaded, and nothing is changed or deleted by the check.
- **Quarantine** moves a mod out of every folder the game reads, into POI's `quarantine` folder, under a name that cannot load. **Remove** deletes it. Both ask first.
- The on/off switches, duplicate-name warnings and the folder buttons work as before.

## What the scan looks at

POI never runs a mod to test it. It reads the file:

| Looks at | Example of what raises a flag |
|---|---|
| File type | A script or installer in the mods folder; a ".dll" that is not a real program |
| Packing | Sections or scrambled data that hide the code |
| Functions it imports | Download-and-run, injecting code into other programs, reading keystrokes while using the network |
| Text inside | Addresses used to send stolen data out, hidden command lines, Defender tampering, several signs of reading saved passwords together |
| Official files | Files POI itself installs are recognised by checksum and shown as verified |

A single word such as "Discord" or "browser" is not enough to call a file dangerous, because programs with an embedded web page contain such words innocently.

## Limits you should know

- **"No warning signs" is not "safe".** A careful attacker can avoid a checklist. Only add mods from people and sites you trust, and keep your antivirus on.
- The scan can be wrong in both directions. A chat or menu mod that reads keys and uses the internet is shown as "check before using" because malware does the same.
- POI has no database of known malware of its own. That is what the antivirus check is for.
- Mods work by running inside the game, so the scan cannot tell you what a mod does to the game itself, only whether it looks like it goes after your PC or accounts.
