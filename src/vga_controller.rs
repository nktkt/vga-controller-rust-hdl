use rust_hdl::prelude::*;

use crate::tile_map::TileMapRenderer;
use crate::vga_timing::VgaTiming;

// ============================================================
// Top-level VGA Controller
// ============================================================
// Combines VGA timing generator + tile map renderer.
// Delays hsync/vsync by 2 cycles to match the renderer's pipeline latency.
// ============================================================

#[derive(LogicBlock)]
pub struct VgaController {
    // --- Clock ---
    pub clock: Signal<In, Clock>,

    // --- VGA output ---
    pub hsync: Signal<Out, Bit>,
    pub vsync: Signal<Out, Bit>,
    pub red: Signal<Out, Bits<4>>,
    pub green: Signal<Out, Bits<4>>,
    pub blue: Signal<Out, Bits<4>>,

    // --- Tile map write port ---
    pub tile_write_addr: Signal<In, Bits<13>>,
    pub tile_write_data: Signal<In, Bits<8>>,
    pub tile_write_enable: Signal<In, Bit>,

    // --- Sub-modules ---
    timing: VgaTiming,
    renderer: TileMapRenderer,

    // --- Sync delay pipeline (2 cycles to match renderer latency) ---
    hsync_d1: DFF<Bit>,
    hsync_d2: DFF<Bit>,
    vsync_d1: DFF<Bit>,
    vsync_d2: DFF<Bit>,
}

impl VgaController {
    pub fn new(font_data: &[u8; 2048]) -> Self {
        Self {
            clock: Default::default(),
            hsync: Default::default(),
            vsync: Default::default(),
            red: Default::default(),
            green: Default::default(),
            blue: Default::default(),
            tile_write_addr: Default::default(),
            tile_write_data: Default::default(),
            tile_write_enable: Default::default(),
            timing: VgaTiming::default(),
            renderer: TileMapRenderer::new(font_data),
            hsync_d1: Default::default(),
            hsync_d2: Default::default(),
            vsync_d1: Default::default(),
            vsync_d2: Default::default(),
        }
    }
}

impl Logic for VgaController {
    #[hdl_gen]
    fn update(&mut self) {
        // Route clock to sub-modules and delay DFFs
        self.timing.clock.next = self.clock.val();
        self.renderer.clock.next = self.clock.val();
        dff_setup!(self, clock, hsync_d1, hsync_d2, vsync_d1, vsync_d2);

        // Connect timing outputs -> renderer inputs
        self.renderer.pixel_x.next = self.timing.pixel_x.val();
        self.renderer.pixel_y.next = self.timing.pixel_y.val();
        self.renderer.display_enable.next = self.timing.display_enable.val();

        // Connect tile map write port
        self.renderer.write_addr.next = self.tile_write_addr.val();
        self.renderer.write_data.next = self.tile_write_data.val();
        self.renderer.write_enable.next = self.tile_write_enable.val();

        // Delay hsync/vsync by 2 cycles to align with renderer pipeline
        self.hsync_d1.d.next = self.timing.hsync.val();
        self.hsync_d2.d.next = self.hsync_d1.q.val();
        self.vsync_d1.d.next = self.timing.vsync.val();
        self.vsync_d2.d.next = self.vsync_d1.q.val();

        // Output delayed sync signals and rendered colors
        self.hsync.next = self.hsync_d2.q.val();
        self.vsync.next = self.vsync_d2.q.val();
        self.red.next = self.renderer.red.val();
        self.green.next = self.renderer.green.val();
        self.blue.next = self.renderer.blue.val();
    }
}
