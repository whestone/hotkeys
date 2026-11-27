// Programmsymbol: das App-Logo – weißes ⌘ auf blauem, abgerundetem Quadrat.
// Wird von main.rs (Fenster/Taskleiste) und build.rs (Symbol der .exe) benutzt,
// deshalb ohne Abhängigkeiten; das ⌘ wird geometrisch gezeichnet statt aus einer
// Schrift, damit es in jeder Größe scharf ist.

/// Zeichnet das Symbol in `size`×`size` Pixeln, Ergebnis als RGBA (Zeilen von oben).
pub fn render(size: u32) -> Vec<u8> {
    let s = size as usize;
    let k = size as f32 / 64.0; // Entwurf ist auf 64 px ausgelegt
    let mut rgba = vec![0u8; s * s * 4];

    // Hintergrund: abgerundetes Quadrat, Kante 1 px weich
    let (b0, b1, br) = (2.0 * k, 62.0 * k, 17.0 * k);
    // ⌘: inneres Quadrat (halbe Seite d), vier Schlaufen (Radius r) um (±m, ±m)
    let (d, r) = (5.6 * k, 5.9 * k);
    let m = d + r;
    let half_w = (1.8 * k).max(0.6); // halbe Strichbreite, mind. ~1,2 px
    let c = 32.0 * k;

    for y in 0..s {
        for x in 0..s {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);

            let cx = fx.clamp(b0 + br, b1 - br);
            let cy = fy.clamp(b0 + br, b1 - br);
            let bg = (0.5 - (((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt() - br)).clamp(0.0, 1.0);

            // Symmetrisch: auf einen Quadranten falten
            let (px, py) = ((fx - c).abs(), (fy - c).abs());
            // Seiten des inneren Quadrats, verlängert bis zu den Schlaufen
            let seg = |a: f32, b: f32| -> f32 {
                let t = b.clamp(0.0, m);
                ((a - d).powi(2) + (b - t).powi(2)).sqrt()
            };
            let mut dist = seg(px, py).min(seg(py, px));
            // Schlaufe: Kreis um (m, m) ohne das zur Mitte zeigende Viertel
            let (vx, vy) = (px - m, py - m);
            if vx >= 0.0 || vy >= 0.0 {
                dist = dist.min(((vx * vx + vy * vy).sqrt() - r).abs());
            }
            let glyph = (half_w - dist + 0.5).clamp(0.0, 1.0);

            // Akzent #6C8CFF, Zeichen weiß
            let i = (y * s + x) * 4;
            let accent = [0x6c as f32, 0x8c as f32, 0xff as f32];
            for (ch, a) in accent.iter().enumerate() {
                rgba[i + ch] = (a * (1.0 - glyph) + 255.0 * glyph) as u8;
            }
            rgba[i + 3] = (bg * 255.0) as u8;
        }
    }
    rgba
}
