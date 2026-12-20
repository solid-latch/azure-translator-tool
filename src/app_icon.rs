fn sdf_rounded_box(px: f32, py: f32, cx: f32, cy: f32, half_extent: f32, radius: f32) -> f32 {
    let inner = (half_extent - radius).max(0.0);
    let qx = (px - cx).abs() - inner;
    let qy = (py - cy).abs() - inner;
    let outside = qx.max(0.0).hypot(qy.max(0.0));
    let inside = qx.max(qy).min(0.0);
    outside + inside - radius
}

fn sdf_line_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let vx = bx - ax;
    let vy = by - ay;
    let wx = px - ax;
    let wy = py - ay;
    let len_sq = vx * vx + vy * vy;
    let t = if len_sq > 1e-6 {
        ((wx * vx + wy * vy) / len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dx = px - (ax + t * vx);
    let dy = py - (ay + t * vy);
    dx.hypot(dy)
}

fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Generates a deterministic, anti-aliased straight-RGBA (`size * size * 4` bytes) application & tray icon.
pub fn generate_app_icon_rgba(size: u32) -> Vec<u8> {
    if size == 0 {
        return Vec::new();
    }
    let sz = size as usize;
    let mut buf = vec![0u8; sz * sz * 4];
    let s = size as f32;
    let center = s * 0.5;
    let margin = (s * 0.04).max(0.75);
    let half_extent = (center - margin).max(1.0);
    let corner_radius = s * 0.22;

    // Viewfinder corner brackets geometry
    let b0 = s * 0.20;
    let b1 = s * 0.80;
    let arm = s * 0.13;
    let bracket_r = (s * 0.036).max(0.65);
    let bracket_segs: [(f32, f32, f32, f32); 8] = [
        (b0, b0, b0 + arm, b0),
        (b0, b0, b0, b0 + arm),
        (b1 - arm, b0, b1, b0),
        (b1, b0, b1, b0 + arm),
        (b1 - arm, b1, b1, b1),
        (b1, b1 - arm, b1, b1),
        (b0, b1, b0 + arm, b1),
        (b0, b1 - arm, b0, b1),
    ];

    // Central geometric 'A' translation emblem
    let apex = (s * 0.50, s * 0.27);
    let foot_l = (s * 0.33, s * 0.72);
    let foot_r = (s * 0.67, s * 0.72);
    let bar_l = (s * 0.39, s * 0.56);
    let bar_r = (s * 0.61, s * 0.56);
    let glyph_r = (s * 0.050).max(0.85);
    let glyph_segs: [(f32, f32, f32, f32); 3] = [
        (apex.0, apex.1, foot_l.0, foot_l.1),
        (apex.0, apex.1, foot_r.0, foot_r.1),
        (bar_l.0, bar_l.1, bar_r.0, bar_r.1),
    ];

    for y in 0..size {
        for x in 0..size {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;

            let badge_sdf = sdf_rounded_box(px, py, center, center, half_extent, corner_radius);
            let badge_alpha = (0.5 - badge_sdf).clamp(0.0, 1.0);
            if badge_alpha <= 0.0 {
                continue;
            }

            // Deep navy/cobalt diagonal gradient: rgb(30, 64, 175) -> rgb(15, 23, 42)
            let grad_t = (((px / s) + (py / s)) * 0.5).clamp(0.0, 1.0);
            let mut r = lerp_f32(30.0, 15.0, grad_t);
            let mut g = lerp_f32(64.0, 23.0, grad_t);
            let mut b = lerp_f32(175.0, 42.0, grad_t);

            // Subtle bright inner border: rgb(96, 165, 250)
            let border_dist = (badge_sdf + 0.85).abs();
            let border_cov = (0.95 - border_dist).clamp(0.0, 1.0) * 0.58;
            if border_cov > 0.0 {
                r = lerp_f32(r, 96.0, border_cov);
                g = lerp_f32(g, 165.0, border_cov);
                b = lerp_f32(b, 250.0, border_cov);
            }

            // Viewfinder brackets: rgb(147, 197, 253)
            let mut min_bracket_d = f32::INFINITY;
            for &(ax, ay, bx, by) in &bracket_segs {
                min_bracket_d = min_bracket_d.min(sdf_line_segment(px, py, ax, ay, bx, by));
            }
            let bracket_cov = (0.5 - (min_bracket_d - bracket_r)).clamp(0.0, 1.0);
            if bracket_cov > 0.0 {
                r = lerp_f32(r, 147.0, bracket_cov);
                g = lerp_f32(g, 197.0, bracket_cov);
                b = lerp_f32(b, 253.0, bracket_cov);
            }

            // Central crisp white 'A' emblem: rgb(248, 250, 252)
            let mut min_glyph_d = f32::INFINITY;
            for &(ax, ay, bx, by) in &glyph_segs {
                min_glyph_d = min_glyph_d.min(sdf_line_segment(px, py, ax, ay, bx, by));
            }
            let glyph_cov = (0.5 - (min_glyph_d - glyph_r)).clamp(0.0, 1.0);
            if glyph_cov > 0.0 {
                r = lerp_f32(r, 248.0, glyph_cov);
                g = lerp_f32(g, 250.0, glyph_cov);
                b = lerp_f32(b, 252.0, glyph_cov);
            }

            let idx = ((y as usize) * sz + (x as usize)) * 4;
            buf[idx] = r.round().clamp(0.0, 255.0) as u8;
            buf[idx + 1] = g.round().clamp(0.0, 255.0) as u8;
            buf[idx + 2] = b.round().clamp(0.0, 255.0) as u8;
            buf[idx + 3] = (badge_alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    buf
}
