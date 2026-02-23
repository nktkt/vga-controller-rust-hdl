use rust_hdl::prelude::*;
use vga_controller::font::default_font;
use vga_controller::vga_controller::VgaController;
use vga_controller::vga_timing::VgaTiming;

// ============================================================
// VGA Timing Generator Tests
// ============================================================

#[test]
fn timing_counter_advances() {
    let mut timing = VgaTiming::default();
    timing.connect_all();

    let mut sim = simple_sim!(VgaTiming, clock, 25_000_000, ep, {
        let mut x = ep.init()?;
        wait_clock_cycle!(ep, clock, x);
        sim_assert_eq!(ep, x.pixel_x.val(), 1_u32.to_bits::<10>(), x);
        wait_clock_cycles!(ep, clock, x, 9);
        sim_assert_eq!(ep, x.pixel_x.val(), 10_u32.to_bits::<10>(), x);
        ep.done(x)
    });

    sim.run(Box::new(timing), sim_time::ONE_MILLISECOND).unwrap();
}

#[test]
fn timing_h_counter_wraps_at_800() {
    let mut timing = VgaTiming::default();
    timing.connect_all();

    let mut sim = simple_sim!(VgaTiming, clock, 25_000_000, ep, {
        let mut x = ep.init()?;
        wait_clock_cycles!(ep, clock, x, 800);
        sim_assert_eq!(ep, x.pixel_x.val(), 0_u32.to_bits::<10>(), x);
        sim_assert_eq!(ep, x.pixel_y.val(), 1_u32.to_bits::<10>(), x);
        ep.done(x)
    });

    sim.run(Box::new(timing), sim_time::ONE_MILLISECOND).unwrap();
}

#[test]
fn timing_hsync_active_low_at_correct_position() {
    let mut timing = VgaTiming::default();
    timing.connect_all();

    let mut sim = simple_sim!(VgaTiming, clock, 25_000_000, ep, {
        let mut x = ep.init()?;
        // Just before hsync: pixel 655
        wait_clock_cycles!(ep, clock, x, 655);
        sim_assert_eq!(ep, x.pixel_x.val(), 655_u32.to_bits::<10>(), x);
        sim_assert_eq!(ep, x.hsync.val(), true, x);
        // hsync starts at pixel 656
        wait_clock_cycle!(ep, clock, x);
        sim_assert_eq!(ep, x.hsync.val(), false, x);
        // Last pixel of hsync: 751
        wait_clock_cycles!(ep, clock, x, 95);
        sim_assert_eq!(ep, x.pixel_x.val(), 751_u32.to_bits::<10>(), x);
        sim_assert_eq!(ep, x.hsync.val(), false, x);
        // hsync ends at pixel 752
        wait_clock_cycle!(ep, clock, x);
        sim_assert_eq!(ep, x.hsync.val(), true, x);
        ep.done(x)
    });

    sim.run(Box::new(timing), sim_time::ONE_MILLISECOND).unwrap();
}

#[test]
fn timing_display_enable_boundaries() {
    let mut timing = VgaTiming::default();
    timing.connect_all();

    let mut sim = simple_sim!(VgaTiming, clock, 25_000_000, ep, {
        let mut x = ep.init()?;
        // pixel (0,0): DE=true
        sim_assert_eq!(ep, x.display_enable.val(), true, x);
        // pixel 639: DE=true
        wait_clock_cycles!(ep, clock, x, 639);
        sim_assert_eq!(ep, x.display_enable.val(), true, x);
        // pixel 640: DE=false
        wait_clock_cycle!(ep, clock, x);
        sim_assert_eq!(ep, x.display_enable.val(), false, x);
        ep.done(x)
    });

    sim.run(Box::new(timing), sim_time::ONE_MILLISECOND).unwrap();
}

#[test]
fn timing_vsync_at_correct_line() {
    let mut timing = VgaTiming::default();
    timing.connect_all();

    let mut sim = simple_sim!(VgaTiming, clock, 25_000_000, ep, {
        let mut x = ep.init()?;
        // Use watch for long waits (much faster than wait_clock_cycles for large N)
        x = ep.watch(|x| x.pixel_y.val() == 489_u32.to_bits::<10>(), x)?;
        sim_assert_eq!(ep, x.vsync.val(), true, x);
        x = ep.watch(|x| x.pixel_y.val() == 490_u32.to_bits::<10>(), x)?;
        sim_assert_eq!(ep, x.vsync.val(), false, x);
        x = ep.watch(|x| x.pixel_y.val() == 492_u32.to_bits::<10>(), x)?;
        sim_assert_eq!(ep, x.vsync.val(), true, x);
        ep.done(x)
    });

    sim.run(Box::new(timing), 20 * sim_time::ONE_MILLISECOND).unwrap();
}

#[test]
fn timing_full_frame_wraps() {
    let mut timing = VgaTiming::default();
    timing.connect_all();

    let mut sim = simple_sim!(VgaTiming, clock, 25_000_000, ep, {
        let mut x = ep.init()?;
        // Wait for last line, then wrap to line 0
        x = ep.watch(|x| x.pixel_y.val() == 524_u32.to_bits::<10>(), x)?;
        x = ep.watch(|x| x.pixel_y.val() == 0_u32.to_bits::<10>(), x)?;
        sim_assert_eq!(ep, x.pixel_y.val(), 0_u32.to_bits::<10>(), x);
        ep.done(x)
    });

    sim.run(Box::new(timing), 20 * sim_time::ONE_MILLISECOND).unwrap();
}

// ============================================================
// VGA Controller Integration Tests
// ============================================================

#[test]
fn controller_hsync_delayed_by_2_cycles() {
    let font = default_font();
    let mut vga = VgaController::new(&font);
    vga.connect_all();

    let mut sim = simple_sim!(VgaController, clock, 25_000_000, ep, {
        let mut x = ep.init()?;
        // After 3 cycles, sync delay pipeline is filled
        wait_clock_cycles!(ep, clock, x, 3);
        sim_assert_eq!(ep, x.hsync.val(), true, x);
        sim_assert_eq!(ep, x.vsync.val(), true, x);
        // Timing hsync goes false at pixel 656. With 2-cycle delay → output at pixel 658.
        wait_clock_cycles!(ep, clock, x, 655);
        sim_assert_eq!(ep, x.hsync.val(), false, x);
        ep.done(x)
    });

    sim.run(Box::new(vga), sim_time::ONE_MILLISECOND).unwrap();
}

#[test]
fn controller_blanking_output_black() {
    let font = default_font();
    let mut vga = VgaController::new(&font);
    vga.connect_all();

    let mut sim = simple_sim!(VgaController, clock, 25_000_000, ep, {
        let mut x = ep.init()?;
        wait_clock_cycles!(ep, clock, x, 644);
        sim_assert_eq!(ep, x.red.val(), 0x0_u32.to_bits::<4>(), x);
        sim_assert_eq!(ep, x.green.val(), 0x0_u32.to_bits::<4>(), x);
        sim_assert_eq!(ep, x.blue.val(), 0x0_u32.to_bits::<4>(), x);
        ep.done(x)
    });

    sim.run(Box::new(vga), sim_time::ONE_MILLISECOND).unwrap();
}

#[test]
fn controller_block_char_renders_foreground() {
    // Write the block character (0x7F = all 0xFF) at tile (0,0).
    // All pixels should be foreground (white) once the pipeline is filled.
    //
    // Pipeline trace for block char (pattern = 0xFF for all rows):
    //   init:       h=0, write tile
    //   +1 wcc:     h=1, RAM wrote data, read returns old (0)
    //   +2 wcc:     h=2, pipe2 has stale tile 0 pattern → background
    //   +3 wcc:     h=3, pipe2 has 0xFF, bit_sel=1 → bit 6 = 1 → FOREGROUND
    //   +4 wcc:     h=4, pipe2 has 0xFF, bit_sel=2 → FOREGROUND
    //   ...
    let font = default_font();
    let mut vga = VgaController::new(&font);
    vga.connect_all();

    let mut sim = simple_sim!(VgaController, clock, 25_000_000, ep, {
        let mut x = ep.init()?;

        // Write block char (0x7F) at tile address 0
        x.tile_write_addr.next = 0_u32.to_bits::<13>();
        x.tile_write_data.next = 0x7F_u32.to_bits::<8>();
        x.tile_write_enable.next = true;
        wait_clock_cycle!(ep, clock, x); // h=1, write committed
        x.tile_write_enable.next = false;

        // Wait 2 more cycles: pipeline fills with correct data
        wait_clock_cycles!(ep, clock, x, 2); // h=3

        // At h=3: pipe2_pattern=0xFF, pipe2_bit_sel=1 → pixel_on=1 → FOREGROUND
        sim_assert_eq!(ep, x.red.val(), 0xF_u32.to_bits::<4>(), x);
        sim_assert_eq!(ep, x.green.val(), 0xF_u32.to_bits::<4>(), x);
        sim_assert_eq!(ep, x.blue.val(), 0xF_u32.to_bits::<4>(), x);

        // Next few pixels should also be foreground
        wait_clock_cycle!(ep, clock, x);
        sim_assert_eq!(ep, x.red.val(), 0xF_u32.to_bits::<4>(), x);
        wait_clock_cycle!(ep, clock, x);
        sim_assert_eq!(ep, x.red.val(), 0xF_u32.to_bits::<4>(), x);

        ep.done(x)
    });

    sim.run(Box::new(vga), sim_time::ONE_MILLISECOND).unwrap();
}

#[test]
fn controller_char_a_pixel_pattern() {
    // Write 'A' (0x41) at tile (0,0) and verify the bit pattern of row 0.
    // 'A' row 0 = 0x18 = 0b00011000
    //   tile pixel index: 0 1 2 3 4 5 6 7
    //   bit position:     7 6 5 4 3 2 1 0
    //   pixel value:      0 0 0 1 1 0 0 0
    //
    // Pipeline output mapping (pixel N appears at h_count = N+3 due to write+pipeline):
    //   h=2: pixel 0 (STALE - wrong tile data, shows background)
    //   h=3: pixel 1, bit 6 = 0 → background
    //   h=4: pixel 2, bit 5 = 0 → background
    //   h=5: pixel 3, bit 4 = 1 → FOREGROUND ✓
    //   h=6: pixel 4, bit 3 = 1 → FOREGROUND ✓
    //   h=7: pixel 5, bit 2 = 0 → background
    let font = default_font();
    let mut vga = VgaController::new(&font);
    vga.connect_all();

    let mut sim = simple_sim!(VgaController, clock, 25_000_000, ep, {
        let mut x = ep.init()?;

        // Write 'A' at tile address 0
        x.tile_write_addr.next = 0_u32.to_bits::<13>();
        x.tile_write_data.next = 0x41_u32.to_bits::<8>();
        x.tile_write_enable.next = true;
        wait_clock_cycle!(ep, clock, x); // h=1
        x.tile_write_enable.next = false;

        // h=1 → h=3: 2 cycles
        wait_clock_cycles!(ep, clock, x, 2); // h=3
        // pixel 1 of 'A' row 0: bit 6 of 0x18 = 0 → background
        sim_assert_eq!(ep, x.red.val(), 0x0_u32.to_bits::<4>(), x);
        sim_assert_eq!(ep, x.blue.val(), 0x1_u32.to_bits::<4>(), x);

        wait_clock_cycle!(ep, clock, x); // h=4
        // pixel 2: bit 5 = 0 → background
        sim_assert_eq!(ep, x.red.val(), 0x0_u32.to_bits::<4>(), x);

        wait_clock_cycle!(ep, clock, x); // h=5
        // pixel 3: bit 4 = 1 → FOREGROUND (white)
        sim_assert_eq!(ep, x.red.val(), 0xF_u32.to_bits::<4>(), x);
        sim_assert_eq!(ep, x.green.val(), 0xF_u32.to_bits::<4>(), x);
        sim_assert_eq!(ep, x.blue.val(), 0xF_u32.to_bits::<4>(), x);

        wait_clock_cycle!(ep, clock, x); // h=6
        // pixel 4: bit 3 = 1 → FOREGROUND
        sim_assert_eq!(ep, x.red.val(), 0xF_u32.to_bits::<4>(), x);

        wait_clock_cycle!(ep, clock, x); // h=7
        // pixel 5: bit 2 = 0 → background
        sim_assert_eq!(ep, x.red.val(), 0x0_u32.to_bits::<4>(), x);
        sim_assert_eq!(ep, x.blue.val(), 0x1_u32.to_bits::<4>(), x);

        ep.done(x)
    });

    sim.run(Box::new(vga), sim_time::ONE_MILLISECOND).unwrap();
}

#[test]
fn controller_empty_tile_shows_background() {
    let font = default_font();
    let mut vga = VgaController::new(&font);
    vga.connect_all();

    let mut sim = simple_sim!(VgaController, clock, 25_000_000, ep, {
        let mut x = ep.init()?;
        // RAM defaults to 0 → tile 0 → all-zero pattern → background
        wait_clock_cycles!(ep, clock, x, 10);
        sim_assert_eq!(ep, x.red.val(), 0x0_u32.to_bits::<4>(), x);
        sim_assert_eq!(ep, x.green.val(), 0x0_u32.to_bits::<4>(), x);
        sim_assert_eq!(ep, x.blue.val(), 0x1_u32.to_bits::<4>(), x);
        ep.done(x)
    });

    sim.run(Box::new(vga), sim_time::ONE_MILLISECOND).unwrap();
}

// ============================================================
// Font Data Tests
// ============================================================

#[test]
fn font_data_integrity() {
    let font = default_font();

    let a_base = 0x41 * 8;
    assert_eq!(font[a_base], 0x18);
    assert_eq!(font[a_base + 1], 0x24);
    assert_eq!(font[a_base + 2], 0x42);
    assert_eq!(font[a_base + 3], 0x7E);
    assert_eq!(font[a_base + 4], 0x42);
    assert_eq!(font[a_base + 5], 0x42);

    for i in 0..8 {
        assert_eq!(font[0x20 * 8 + i], 0x00);
    }
    for i in 0..8 {
        assert_eq!(font[0x7F * 8 + i], 0xFF);
    }
    for i in 0..8 {
        assert_eq!(font[i], 0x00);
    }
}

#[test]
fn verilog_generation_succeeds() {
    let font = default_font();
    let mut vga = VgaController::new(&font);
    vga.connect_all();

    let verilog = generate_verilog(&vga);
    assert!(!verilog.is_empty());
    assert!(verilog.contains("module top"));
    assert!(verilog.contains("hsync"));
    assert!(verilog.contains("vsync"));
    assert!(verilog.contains("tile_ram"));
    assert!(verilog.contains("pattern_rom"));
}
