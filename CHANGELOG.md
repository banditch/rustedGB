# Changelog

Notable changes are summarized here. This is the first public release; the Git history preserves the individual development commits.

## [1.0.0] - Unreleased

First public release of rustedGB, completing the DMG emulation learning project.

### Added

- Rust implementation of the Game Boy DMG CPU, memory bus and hardware peripherals.
- ROM-only, MBC1, MBC2, MBC3 and MBC5 cartridge support for supported configurations.
- Battery-backed RAM and RTC persistence.
- DMG post-boot initialization.
- Native GPUI frontend with integrated debugger, hexadecimal and ASCII memory inspection, disassembly, breakpoints and hardware inspectors.
- Detachable display, separate serial console and configurable joypad window.
- Execution controls, instruction and frame stepping, speed selection and keyboard shortcuts.

### Changed

- Migrated the desktop frontend from egui/eframe to GPUI.
- Separated presentation and emulation scheduling; reduced unnecessary window refreshes and grouped display drawing operations.
- Expanded the RTC persistence format from 13 to 21 bytes to store sub-second timing.
- Synchronized the active RTC with emulated T-cycles for deterministic timing relative to the CPU.

### Fixed

- CPU interrupt recognition during opcode fetch.
- OAM DMA startup, restart and bus release timing.
- LCD startup, PPU mode timing and STAT interrupts.
- APU frame sequencer synchronization with DIV falling edges.
- RTC register writes, independent counter increments, out-of-range values, rollover, sticky carry and halt/resume behavior.
- RTC sub-second phase resets on seconds-register writes and phase preservation during halt.

### Validation

- 744/744 unit tests passed at the final development milestone.
- Successful manual DMG diagnostic checks with Blargg, Mooneye, dmg-acid2 and Mealybug Tearoom.
- rtc3test: all 23 basic, range and sub-second checks passed, with all eight sub-second measurements matching the expected values at the displayed precision.

### Known limitations

- Native CGB emulation, save states and link-cable multiplayer are outside the release scope.
- The deterministic RTC follows emulated time during execution, including the effects of emulator pause and speed controls.
- Legacy 13-byte RTC files are not supported by the new format.
- macOS is the validated desktop platform; exhaustive game compatibility and other platforms have not been verified.

No active development is planned after this release.
