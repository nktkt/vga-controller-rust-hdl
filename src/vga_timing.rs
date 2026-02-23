use rust_hdl::prelude::*;

// ============================================================
// VGA 640x480 @ 60Hz Timing Parameters
// ============================================================
// Pixel clock: 25.175 MHz
//
// Horizontal (in pixels):
//   Visible:    640
//   Front porch: 16
//   Sync pulse:  96
//   Back porch:  48
//   Total:      800
//
// Vertical (in lines):
//   Visible:    480
//   Front porch: 10
//   Sync pulse:   2
//   Back porch:  33
//   Total:      525
//
// Sync polarity: both active-low
// ============================================================

/// VGA timing generator for 640x480 @ 60Hz.
/// Generates hsync, vsync, display-enable, and pixel coordinates.
#[derive(LogicBlock, Default)]
pub struct VgaTiming {
    /// 25.175 MHz pixel clock input
    pub clock: Signal<In, Clock>,

    /// Horizontal sync (active-low)
    pub hsync: Signal<Out, Bit>,
    /// Vertical sync (active-low)
    pub vsync: Signal<Out, Bit>,
    /// High when in visible display area
    pub display_enable: Signal<Out, Bit>,
    /// Current pixel X coordinate (0..639 when visible)
    pub pixel_x: Signal<Out, Bits<10>>,
    /// Current pixel Y coordinate (0..479 when visible)
    pub pixel_y: Signal<Out, Bits<10>>,

    // Internal counters
    h_count: DFF<Bits<10>>,
    v_count: DFF<Bits<10>>,
}

impl Logic for VgaTiming {
    #[hdl_gen]
    fn update(&mut self) {
        // Clock the DFFs
        dff_setup!(self, clock, h_count, v_count);

        // --- Horizontal counter ---
        if self.h_count.q.val() == 799_u32.to_bits::<10>() {
            self.h_count.d.next = 0_u32.to_bits::<10>();
        } else {
            self.h_count.d.next = self.h_count.q.val() + 1_u32.to_bits::<10>();
        }

        // --- Vertical counter ---
        if self.h_count.q.val() == 799_u32.to_bits::<10>() {
            if self.v_count.q.val() == 524_u32.to_bits::<10>() {
                self.v_count.d.next = 0_u32.to_bits::<10>();
            } else {
                self.v_count.d.next = self.v_count.q.val() + 1_u32.to_bits::<10>();
            }
        } else {
            self.v_count.d.next = self.v_count.q.val();
        }

        // --- Sync signals (active-low) ---
        // hsync active during pixels 656..751 (front porch=16, sync pulse=96)
        self.hsync.next = true;
        if self.h_count.q.val() >= 656_u32.to_bits::<10>()
            && self.h_count.q.val() < 752_u32.to_bits::<10>()
        {
            self.hsync.next = false;
        }

        // vsync active during lines 490..491 (front porch=10, sync pulse=2)
        self.vsync.next = true;
        if self.v_count.q.val() >= 490_u32.to_bits::<10>()
            && self.v_count.q.val() < 492_u32.to_bits::<10>()
        {
            self.vsync.next = false;
        }

        // --- Display enable ---
        self.display_enable.next = false;
        if self.h_count.q.val() < 640_u32.to_bits::<10>()
            && self.v_count.q.val() < 480_u32.to_bits::<10>()
        {
            self.display_enable.next = true;
        }

        // --- Pixel coordinates ---
        self.pixel_x.next = self.h_count.q.val();
        self.pixel_y.next = self.v_count.q.val();
    }
}
