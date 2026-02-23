use rust_hdl::prelude::*;

// ============================================================
// Tile Map Renderer
// ============================================================
// Screen: 640x480 pixels = 80x60 tiles (8x8 pixels each)
//
// Architecture:
//   tile_map RAM  : 8192 entries x 8-bit (13-bit addr, covers 80*60=4800)
//   pattern ROM   : 2048 entries x 8-bit (11-bit addr)
//                   Address = tile_index[7:0] * 8 + pixel_row[2:0]
//                   Each byte = 8 horizontal pixels (MSB=left)
//
// Pipeline (2-cycle latency):
//   Cycle N  : Compute tile map address from pixel coords, latch sub-pixel X
//              and pixel_y[2:0] into pipe1
//   Cycle N+1: RAM read_data available (tile index), compute pattern ROM addr,
//              ROM outputs pattern byte. Latch into pipe2.
//   Cycle N+2: Select pixel bit from pattern, output RGB.
//
// The 2-cycle latency means hsync/vsync must also be delayed by 2 cycles
// at the top level to align sync signals with pixel colors.
// ============================================================

#[derive(LogicBlock)]
pub struct TileMapRenderer {
    // --- Clock ---
    pub clock: Signal<In, Clock>,

    // --- Pixel input from timing generator ---
    pub pixel_x: Signal<In, Bits<10>>,
    pub pixel_y: Signal<In, Bits<10>>,
    pub display_enable: Signal<In, Bit>,

    // --- Pixel output (delayed by 2 cycles from input) ---
    pub red: Signal<Out, Bits<4>>,
    pub green: Signal<Out, Bits<4>>,
    pub blue: Signal<Out, Bits<4>>,

    // --- Tile map write port (for external updates) ---
    pub write_addr: Signal<In, Bits<13>>,
    pub write_data: Signal<In, Bits<8>>,
    pub write_enable: Signal<In, Bit>,

    // --- Internal: tile map RAM ---
    tile_ram: RAM<Bits<8>, 13>,

    // --- Internal: pattern ROM ---
    pattern_rom: ROM<Bits<8>, 11>,

    // --- Pipeline stage 1 registers ---
    pipe1_bit_sel: DFF<Bits<3>>,
    pipe1_pixel_row: DFF<Bits<3>>,
    pipe1_de: DFF<Bit>,

    // --- Pipeline stage 2 registers ---
    pipe2_pattern: DFF<Bits<8>>,
    pipe2_bit_sel: DFF<Bits<3>>,
    pipe2_de: DFF<Bit>,

    // --- Local signals for intermediate computations ---
    tile_col: Signal<Local, Bits<10>>,
    tile_row: Signal<Local, Bits<10>>,
    row_x64: Signal<Local, Bits<13>>,
    row_x16: Signal<Local, Bits<13>>,
    row_x80: Signal<Local, Bits<13>>,
    tile_addr: Signal<Local, Bits<13>>,
    tile_index: Signal<Local, Bits<11>>,
    pixel_row_in_tile: Signal<Local, Bits<11>>,
    pattern_addr: Signal<Local, Bits<11>>,
    bit_sel_inv: Signal<Local, Bits<3>>,
    pixel_on: Signal<Local, Bit>,
}

impl TileMapRenderer {
    pub fn new(font_data: &[u8; 2048]) -> Self {
        let mut rom_values = std::collections::BTreeMap::new();
        for (i, &byte) in font_data.iter().enumerate() {
            rom_values.insert(i.to_bits::<11>(), (byte as u128).to_bits::<8>());
        }
        Self {
            clock: Default::default(),
            pixel_x: Default::default(),
            pixel_y: Default::default(),
            display_enable: Default::default(),
            red: Default::default(),
            green: Default::default(),
            blue: Default::default(),
            write_addr: Default::default(),
            write_data: Default::default(),
            write_enable: Default::default(),
            tile_ram: Default::default(),
            pattern_rom: ROM::new(rom_values),
            pipe1_bit_sel: Default::default(),
            pipe1_pixel_row: Default::default(),
            pipe1_de: Default::default(),
            pipe2_pattern: Default::default(),
            pipe2_bit_sel: Default::default(),
            pipe2_de: Default::default(),
            tile_col: Default::default(),
            tile_row: Default::default(),
            row_x64: Default::default(),
            row_x16: Default::default(),
            row_x80: Default::default(),
            tile_addr: Default::default(),
            tile_index: Default::default(),
            pixel_row_in_tile: Default::default(),
            pattern_addr: Default::default(),
            bit_sel_inv: Default::default(),
            pixel_on: Default::default(),
        }
    }
}

impl Logic for TileMapRenderer {
    #[hdl_gen]
    fn update(&mut self) {
        // Clock all sequential elements
        dff_setup!(self, clock, pipe1_bit_sel, pipe1_pixel_row, pipe1_de,
                   pipe2_pattern, pipe2_bit_sel, pipe2_de);
        self.tile_ram.read_clock.next = self.clock.val();
        self.tile_ram.write_clock.next = self.clock.val();
        self.pattern_rom.address.next = 0_u32.to_bits::<11>();

        // ========================================
        // Stage 0: Compute tile map read address
        // ========================================
        // tile_col = pixel_x / 8, tile_row = pixel_y / 8
        self.tile_col.next = self.pixel_x.val() >> 3;
        self.tile_row.next = self.pixel_y.val() >> 3;

        // tile_map_addr = tile_row * 80 + tile_col
        // row*80 = row*64 + row*16
        self.row_x64.next = bit_cast::<13, 10>(self.tile_row.val()) << 6;
        self.row_x16.next = bit_cast::<13, 10>(self.tile_row.val()) << 4;
        self.row_x80.next = self.row_x64.val() + self.row_x16.val();
        self.tile_addr.next = self.row_x80.val() + bit_cast::<13, 10>(self.tile_col.val());

        // Set RAM read address
        self.tile_ram.read_address.next = self.tile_addr.val();

        // RAM write port
        self.tile_ram.write_address.next = self.write_addr.val();
        self.tile_ram.write_data.next = self.write_data.val();
        self.tile_ram.write_enable.next = self.write_enable.val();

        // Pipeline: save bit selection (pixel_x[2:0]), pixel row (pixel_y[2:0]),
        // and display_enable
        self.pipe1_bit_sel.d.next = self.pixel_x.val().get_bits::<3>(0);
        self.pipe1_pixel_row.d.next = self.pixel_y.val().get_bits::<3>(0);
        self.pipe1_de.d.next = self.display_enable.val();

        // ========================================
        // Stage 1: Tile index -> pattern ROM address
        // ========================================
        // Use pipelined pixel_row (from pipe1) to match the RAM's 1-cycle latency
        self.tile_index.next = bit_cast::<11, 8>(self.tile_ram.read_data.val());
        self.pixel_row_in_tile.next = bit_cast::<11, 3>(self.pipe1_pixel_row.q.val());
        self.pattern_addr.next = (self.tile_index.val() << 3) | self.pixel_row_in_tile.val();
        self.pattern_rom.address.next = self.pattern_addr.val();

        // Pipeline stage 1 -> 2 (ROM is combinational, data available this cycle)
        self.pipe2_bit_sel.d.next = self.pipe1_bit_sel.q.val();
        self.pipe2_de.d.next = self.pipe1_de.q.val();
        self.pipe2_pattern.d.next = self.pattern_rom.data.val();

        // ========================================
        // Stage 2: Output pixel color
        // ========================================
        // Bit 7=leftmost, bit 0=rightmost
        // bit_sel=0 -> read bit 7, bit_sel=7 -> read bit 0
        self.bit_sel_inv.next = 7_u32.to_bits::<3>() - self.pipe2_bit_sel.q.val();
        self.pixel_on.next = self.pipe2_pattern.q.val().get_bit(self.bit_sel_inv.val().index());

        // White on dark-blue
        if self.pipe2_de.q.val() && self.pixel_on.val() {
            self.red.next = 0xF_u32.to_bits::<4>();
            self.green.next = 0xF_u32.to_bits::<4>();
            self.blue.next = 0xF_u32.to_bits::<4>();
        } else if self.pipe2_de.q.val() {
            self.red.next = 0x0_u32.to_bits::<4>();
            self.green.next = 0x0_u32.to_bits::<4>();
            self.blue.next = 0x1_u32.to_bits::<4>();
        } else {
            self.red.next = 0x0_u32.to_bits::<4>();
            self.green.next = 0x0_u32.to_bits::<4>();
            self.blue.next = 0x0_u32.to_bits::<4>();
        }
    }
}
