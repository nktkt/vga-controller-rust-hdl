use rust_hdl::prelude::*;
use vga_controller::font::default_font;
use vga_controller::vga_controller::VgaController;

fn main() {
    // Build the VGA controller with default font
    let font = default_font();
    let mut vga = VgaController::new(&font);
    vga.connect_all();

    // Generate Verilog output
    let verilog = generate_verilog(&vga);
    std::fs::write("vga_controller.v", &verilog).expect("Failed to write Verilog");
    println!("Generated vga_controller.v ({} bytes)", verilog.len());

    // Run a simulation: write "HELLO WORLD!" to tile map, then simulate
    println!("Running simulation...");

    let mut sim = simple_sim!(VgaController, clock, 25_000_000, ep, {
        let mut x = ep.init()?;

        // Write "HELLO WORLD!" starting at tile position (34, 29) = center-ish
        // Address = row * 80 + col = 29 * 80 + 34 = 2354
        let message = b"HELLO WORLD!";
        let base_addr: u32 = 29 * 80 + 34;
        for (i, &ch) in message.iter().enumerate() {
            x.tile_write_addr.next = (base_addr + i as u32).to_bits::<13>();
            x.tile_write_data.next = (ch as u128).to_bits::<8>();
            x.tile_write_enable.next = true;
            wait_clock_cycle!(ep, clock, x);
        }
        // Disable writes
        x.tile_write_enable.next = false;
        wait_clock_cycle!(ep, clock, x);

        // Simulate a few more lines to see output in the trace
        wait_clock_cycles!(ep, clock, x, 2400);

        ep.done(x)
    });

    // Simulate enough time for the testbench to complete
    // 2412 cycles + 12 writes ~ 2424 cycles * 40ns = ~97 µs
    sim.run_to_file(
        Box::new(vga),
        200 * sim_time::ONE_MICROSECOND,
        "vga_sim.vcd",
    )
    .unwrap();

    println!("Simulation done. VCD trace written to vga_sim.vcd");
}
