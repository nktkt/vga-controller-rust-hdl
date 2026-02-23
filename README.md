# VGA Controller (rust-hdl)

A fully synthesizable **VGA 640×480 @60Hz controller** with a **tile-map renderer**, written in [rust-hdl](https://github.com/samitbasu/rust-hdl). Generates Verilog output ready for FPGA synthesis.

## Architecture

```
 pixel_clock (25.175 MHz)
       │
  ┌────▼──────────────┐
  │   VgaTiming        │
  │  h_count (0..799)  │──▶ hsync (active-low, 2-cycle delayed)
  │  v_count (0..524)  │──▶ vsync (active-low, 2-cycle delayed)
  │                    │──▶ display_enable
  │                    │──▶ pixel_x, pixel_y
  └───────┬────────────┘
          │
  ┌───────▼──────────────────────────────────┐
  │       TileMapRenderer (2-stage pipeline) │
  │                                          │
  │  Stage 0: pixel_xy → tile RAM address    │
  │           (row × 80 + col)               │
  │                    ↓                     │
  │  Stage 1: tile_ram[addr] → tile index    │
  │           pattern_rom[index×8 + row]     │
  │                    ↓                     │
  │  Stage 2: bit select → RGB 4:4:4 output  │
  │                                          │
  │  ┌──────────┐  ┌────────────┐            │
  │  │ tile_ram │  │pattern_rom │            │
  │  │8192×8-bit│  │2048×8-bit  │            │
  │  └──────────┘  └────────────┘            │
  └──────────────────────────────────────────┘
          │
     R[3:0] / G[3:0] / B[3:0] + hsync + vsync
```

### Key specs

| Parameter | Value |
|---|---|
| Resolution | 640×480 @ 60 Hz |
| Pixel clock | 25.175 MHz |
| Tile size | 8×8 pixels |
| Tile grid | 80 columns × 60 rows (4800 tiles) |
| Color depth | 12-bit RGB (4:4:4), monochrome per tile |
| Font | Built-in 8×8 CP437-style ASCII (0x20–0x7F) |
| Sync polarity | Active-low (hsync & vsync) |
| Pipeline latency | 2 cycles (hsync/vsync delayed to match) |

## Project structure

```
src/
├── lib.rs               # Module declarations
├── main.rs              # Verilog generation + simulation demo
├── vga_timing.rs        # 640×480 timing generator
├── tile_map.rs          # Tile-map renderer with RAM + ROM
├── font.rs              # 8×8 bitmap font data
└── vga_controller.rs    # Top-level: timing + renderer + sync delay
tests/
└── vga_tests.rs         # 13 integration & unit tests
```

## Getting started

### Prerequisites

- Rust toolchain (stable, 2021 edition)

### Build

```bash
cargo build --release
```

### Generate Verilog

```bash
cargo run --release
```

This outputs:
- `vga_controller.v` — synthesizable Verilog (drop into your FPGA toolchain)
- `vga_sim.vcd` — simulation trace (open with [GTKWave](https://gtkwave.sourceforge.net/))

### Run tests

```bash
cargo test
```

All 13 tests verify timing parameters, sync signal alignment, pipeline behavior, pixel-level rendering accuracy, and Verilog generation.

## FPGA integration

The generated `vga_controller.v` exposes a simple top-level interface:

```verilog
module top(
    input  wire        clock,             // 25.175 MHz pixel clock
    output reg         hsync,             // horizontal sync (active-low)
    output reg         vsync,             // vertical sync (active-low)
    output reg  [3:0]  red,               // red channel
    output reg  [3:0]  green,             // green channel
    output reg  [3:0]  blue,              // blue channel
    input  wire [12:0] tile_write_addr,   // tile map write address
    input  wire [7:0]  tile_write_data,   // tile index to write
    input  wire        tile_write_enable  // write enable
);
```

To display text, write ASCII character codes to the tile map via the write port:

```
address = row × 80 + col    (row: 0–59, col: 0–79)
data    = ASCII code         (0x20–0x7F for printable characters)
```

## Design notes

- **Sync delay**: hsync/vsync are delayed by 2 DFF stages to align with the renderer's 2-cycle pipeline latency. Without this, the display would shift 2 pixels horizontally.
- **Pipeline**: Stage 0 computes the tile RAM address. Stage 1 reads the tile index and looks up the pattern ROM (combinational). Stage 2 selects the pixel bit and outputs color.
- **Multiplication-free addressing**: `row × 80` is computed as `(row << 6) + (row << 4)` using only shifts and adds.
- **Font ROM**: Implemented as a combinational ROM (Verilog `case` statement). Pattern data is baked into the bitstream at synthesis time.

## License

MIT
