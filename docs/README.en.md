![Truck Save Studio](cover.svg)

[Русский](../README.md) · **English** · [Releases](https://github.com/TheKiselevPlay-Team/Truck-Save-Studio-ETS2-ATS/releases)

# Truck Save Studio

A portable save editor for **Euro Truck Simulator 2** and **American Truck Simulator** on Windows x64. The interface is available in English and Russian.

### [↓ Download the complete Windows x64 ZIP](https://github.com/TheKiselevPlay-Team/Truck-Save-Studio-ETS2-ATS/releases/latest/download/truck-save-studio.zip)

[EXE checksum](https://github.com/TheKiselevPlay-Team/Truck-Save-Studio-ETS2-ATS/releases/latest/download/SHA256SUMS.txt) · [Report an issue](https://github.com/TheKiselevPlay-Team/Truck-Save-Studio-ETS2-ATS/issues/new)

## Get started

1. Make a manual save, exit the game and let Steam finish syncing.
2. Extract the entire ZIP into a writable folder and run the included `truck-save-studio.exe`. Select **EN** in the toolbar.
3. Pick a game, profile and save slot or drag an SII file into the window. **SII_Decrypt is built in.** It works offline without any path configuration.
4. Review the file path and the proposed changes before applying them. The editor creates a backup before writing.

## What you can edit

- **Profile** — money, experience, level, skills and ADR permits.
- **Map** — search for cities, countries and states in English or Russian. The editor reads installed game, DLC and supported local mod names. An offline [GeoNames index](../assets/geography/NOTICE.md) supplies missing names and countries. Select a city to correct its country. ETS2 translations use map IDs and country codes. IDs can differ between mods. City details flag any automatic Cyrillic rendering. Unresolved IDs are preserved. Unlock cities and roads independently or import discoveries from a compatible save.
- **Vehicle service** — open **Trucks** or **Trailers** and choose **Repair** or **License plate**. Trucks also offer **Refuel** and **Mileage**. Load one save and select an owned vehicle. Fleet repair and refuelling include all owned vehicles of that type, even when filtered out. Restoring permanent wear is optional. Mileage is stored in whole kilometres. ATS accepts miles and rounds the conversion.
- **Trailers → All-time statistics** lets you edit job distance, cargoes delivered and total delivered weight. Enter a whole number for the count and kilograms for the weight, using a decimal point or comma. Select **Save statistics**, review the changes and confirm. The current load, trip history and odometer stay unchanged. Editing requires a separate utilization log for that trailer.
- **Trucks → Mileage** edits the odometer and optionally updates the truck log.
  If the cab reading is correct but My Trucks shows zero, leave the reading unchanged, keep **Update mileage in My Trucks too** checked, confirm the edit and reload that slot. The log total includes accumulated distance and recent trips. The editor adjusts off-duty distance first and reduces accumulated job distance only when necessary. Individual trips and income are preserved. Uncheck sync for readings below the recent trip total. If the log is unavailable, only the odometer changes.
- **License plate** — choose a template or custom text. A stands for a letter and 0 for a digit. For Russia, enter the main text on the left and two or three digits below the flag on the right. Click the left field and press **Ctrl+A** to replace the whole plate text. Both modes save the 12 standard Russian series letters as Latin lookalikes. If letters are missing on an older plate, click **Change plate** and confirm without retyping the number. Reload the edited save in the game. Typing other Russian letters switches to Custom text. The editor lists unsupported characters that require a compatible plate font mod. Kazakhstan and Belarus also have separate region fields. Compatible ETS2 layouts support an optional flag on up to 9 characters. An asterisk marks options requiring a mod. The preview is illustrative and in-game fonts and graphics can differ.
- **Vehicle transfer** — choose **New vehicle** or **Transfer tuning** and load a profile and save in both **Source** and **Recipient**. Both saves must use the same game and supported format. Use the drop-down lists to select the profile and save slot. Review the preview before confirming. A backup is created before writing.
- **New vehicle** — pick an owned truck or single trailer to show the recipient’s garages. Search by city or ID and click a garage in the list. Click the selected source vehicle again to clear the selection and hide the garages. Click **Add to garage**. Trucks require a free bay with no driver. Trailers use the separate garage trailer list. Copies keep tuning and registration with zero wear and mileage. Balance and active vehicles stay unchanged. Check required DLC and mods before confirming.
- **Transfer tuning** — choose a donor vehicle, select a matching recipient and mark the sections to copy. Click **Transfer selected tuning**.
  Both vehicles must have the same model, game and supported save format. Selected sections are replaced in full, including removal of excess parts. Sections missing on the donor stay unchanged. Wheels and chassis require compatible axle layouts. Trailer bodies and chassis require matching definitions without a linked rear trailer. Check part compatibility, DLC and mods in the game.
- **SII files** — preview text, export a copy or convert `game.sii` for use in a text editor.

The built-in road reader covers official Europe and USA map sectors. Use a compatible donor save for modded roads. Full discovery depends on your map and mods.

## Updating

From version 0.6.5, open **Updates**, review **What’s new**, choose **Download update**, then **Install and restart**. Save or discard pending Profile and Map edits first. The editor checks the SHA-256 of both the ZIP and the EXE before replacing its executable. Startup checks can be turned off in Settings.

For 0.6.4 and earlier, download and extract the ZIP once, close the editor and replace only the EXE. Keep the `data` and `backups` folders. For build instructions, see the [project guide](guide.ru.md#сборка).

Please keep saves, personal paths and backup archives out of public issues.

[MIT license](../LICENSE) · Independent community project. Euro Truck Simulator 2 and American Truck Simulator belong to SCS Software.

[SII_Decrypt 1.5.3 source code](https://github.com/TheLazyTomcat/SII_Decrypt/tree/d1cd7921d4667de895288c7227c58df43b63bd21) · © 2016–2023 František Milt · [Mozilla Public License 2.0](https://www.mozilla.org/MPL/2.0/). The build downloads the unmodified x64 tool and verifies its SHA-256 before embedding it.
