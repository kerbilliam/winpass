//! Terminal QR codes for `pass show --qrcode`.
//!
//! Unix pass shells out to `qrencode`. This port renders the code itself so
//! the command works on a stock Windows install. Each pair of QR rows is
//! drawn with Unicode half-blocks, which keeps the code square in a typical
//! console font.

use qrcode::{Color, QrCode};

use crate::error::{PassError, Result};
use crate::secret::SecretString;

pub fn print_qr(secret: &SecretString, label: &str) -> Result<()> {
    let code = QrCode::new(secret.as_bytes())
        .map_err(|_| PassError::msg("Error: could not encode the selected line as a QR code."))?;
    let width = code.width();
    let colors = code.to_colors();

    println!("QR code for {label}:");
    // Quiet zone of one module, then two QR rows per terminal row.
    let quiet = 1usize;
    let total = width + quiet * 2;

    let module = |x: usize, y: usize| -> bool {
        if x < quiet || y < quiet || x >= width + quiet || y >= width + quiet {
            return false;
        }
        colors[(y - quiet) * width + (x - quiet)] == Color::Dark
    };

    let mut y = 0;
    while y < total {
        let mut line = String::new();
        for x in 0..total {
            let top = module(x, y);
            let bottom = if y + 1 < total {
                module(x, y + 1)
            } else {
                false
            };
            let ch = match (top, bottom) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                (false, false) => ' ',
            };
            line.push(ch);
        }
        println!("{line}");
        y += 2;
    }
    Ok(())
}
