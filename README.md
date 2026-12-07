# rustedGB

![Rust](https://img.shields.io/badge/Rust-2024-000000?logo=rust&logoColor=white) ![Platform](https://img.shields.io/badge/validated%20on-macOS-555555) ![Release](https://img.shields.io/badge/version-1.0.0-blue) [![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)

A Game Boy (DMG) emulator written in Rust, with a cycle-aware hardware core and a native GPUI debugging interface.

rustedGB is a personal systems programming project built to learn Rust, computer architecture, hardware emulation and low-level debugging. Version 1.0 marks the completion of that learning milestone rather than the beginning of an actively maintained emulator product.

## Features

**Emulation**

- SM83 CPU, including the CB-prefixed instruction set, interrupts and HALT behavior.
- DMG graphics (PPU), audio (APU), timers, OAM DMA, joypad and serial output.
- ROM-only cartridges and MBC1, MBC2, MBC3 and MBC5 banking for supported cartridge configurations.
- Battery-backed RAM and MBC3 real-time clock persistence (`.sav` and `.rtc`).
- Cycle-driven RTC with independent hardware counters, sub-second precision, halt and carry behavior.

**Debugger**

- Compact GPUI interface with integrated or detached Game Boy display.
- Hexadecimal memory inspector with ASCII representation, disassembly, CPU registers, flags and breakpoints.
- Stack, PPU, timer and graphics inspectors, including tiles, background, window and OAM.
- Run, pause, reset, instruction stepping, frame stepping and adjustable emulation speed.
- Separate serial console and configurable joypad windows.

## Build and run

The release was developed and tested on macOS. Other platforms have not been validated.

Requirements: a current stable Rust toolchain supporting edition 2024, Xcode and its Metal toolchain (required by GPUI on macOS).

```sh
cargo build --release
cargo run --release
```

If the Metal compiler is missing, install the component with:

```sh
xcodebuild -downloadComponent MetalToolchain
```

Open a compatible Game Boy ROM from the File menu or with `Cmd+O`. ROMs are supplied by the user; use only ROM images you are entitled to use.

### Controls

| Game Boy | Default key |
| -------- | ----------- |
| D-pad    | Arrow keys  |
| A / B    | Z / X       |
| Select   | Backspace   |
| Start    | Enter       |

| Application action       | macOS shortcut |
| ------------------------ | -------------- |
| Open ROM                 | Cmd+O          |
| Run / Pause              | Cmd+5 / Cmd+6  |
| Step instruction / frame | Cmd+7 / Cmd+8  |
| Reset                    | Cmd+9          |
| Debugger                 | Cmd+D          |
| Joypad settings          | Cmd+J          |
| Serial console           | Cmd+L          |
| Quit                     | Cmd+Q          |

## Testing and accuracy

```sh
cargo test
```

At the final development milestone, **744 of 744 unit tests passed**. The following diagnostic suites were also exercised successfully on the supported DMG configuration during development:

| Diagnostic suite                                                         | Reported result                                |
| ------------------------------------------------------------------------ | ---------------------------------------------- |
| [Blargg's Game Boy tests](https://github.com/retrio/gb-test-roms)        | Pass                                           |
| [Mooneye Test Suite](https://github.com/Gekkio/mooneye-test-suite)       | Pass                                           |
| [dmg-acid2](https://github.com/mattcurrie/dmg-acid2)                     | Pass                                           |
| [Mealybug Tearoom](https://github.com/mattcurrie/mealybug-tearoom-tests) | Pass                                           |
| [rtc3test](https://github.com/aaaaaa123456789/rtc3test)                  | Basic, range and sub-second tests pass (23/23) |

The ROM checks were performed manually. These results describe the tested cases, not exhaustive hardware compatibility, automated CI coverage or support for every hardware revision.

## Architecture

```text
src/
├── cpu/          # Instruction execution and component timing
├── bus/          # Memory map and hardware peripherals
├── cartridge/    # Cartridge banking, RAM and RTC
├── frontend/     # GPUI, emulation controller, audio and debugger
├── reg.rs        # Register representations
└── main.rs       # Application entry point
```

The emulation core models hardware state separately from the graphical interface. CPU timing drives the emulated peripherals; the frontend schedules execution and presents the state through the debugger.

## What I learned

- Rust ownership, borrowing, enums, traits and binary data representation.
- CPU instruction decoding, memory-mapped I/O, cartridge banking and interrupt handling.
- Cycle-level coordination between CPU, graphics, audio, DMA and timers.
- Hardware-driven debugging, regression testing and interpreting diagnostic ROMs.
- Separating emulation logic from a desktop frontend and managing timing and persistence.

AI assistance was used during development, particularly for the GPUI frontend migration, troubleshooting and some test adaptations. The emulation core was developed as a hands-on learning exercise.

## Scope and limitations

- DMG emulation is the scope of v1.0; native Game Boy Color emulation is not a release goal.
- The active RTC follows emulated cycles for deterministic timing. Pausing or changing emulation speed therefore differs from the behavior of an independent physical cartridge clock. Saved RTC state accounts for elapsed wall-clock time when loaded.
- The current RTC save format uses 21 bytes; older 13-byte RTC files are not supported.
- Compatibility with all commercial games, cartridge variants and operating systems is not guaranteed. Save states and link-cable multiplayer are outside the current scope.

## Project status

**Completed learning project — no active development planned.**

See [CHANGELOG.md](CHANGELOG.md) for the release summary.

## License and acknowledgments

The project is licensed under the [MIT License](LICENSE). Third-party dependencies and diagnostic ROMs retain their respective licenses.

Thanks to the Game Boy emulation community, the authors of [Pan Docs](https://gbdev.io/pandocs/), the diagnostic suites above, and the [GPUI](https://github.com/zed-industries/zed) and Rust communities.

Game Boy is a trademark of Nintendo. rustedGB is an independent project and is not affiliated with Nintendo.

## Project Status

rustedGB is considered complete as a personal learning project. Its primary goal was to explore Rust, systems programming, computer architecture, and hardware emulation.

Active development is currently on hold, but the repository remains open to community contributions.

Bug reports, improvements, and pull requests are welcome.
