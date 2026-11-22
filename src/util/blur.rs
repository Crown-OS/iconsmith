/// Box-blurs a row-major `width`×`height` grid in place, `passes` times per
/// axis. Three passes approximate a Gaussian with σ ≈ `radius`.
pub fn box_blur(values: &mut [f32], width: usize, height: usize, radius: usize, passes: usize) {
    let mut line = vec![0.0; width.max(height)];
    let mut scratch = vec![0.0; width.max(height)];
    for _ in 0..passes {
        for row in values.chunks_exact_mut(width) {
            blur_line(row, &mut scratch[..width], radius);
        }
        for column in 0..width {
            let line = &mut line[..height];
            for (y, value) in line.iter_mut().enumerate() {
                *value = values[y * width + column];
            }
            blur_line(line, &mut scratch[..height], radius);
            for (y, value) in line.iter().enumerate() {
                values[y * width + column] = *value;
            }
        }
    }
}

fn blur_line(line: &mut [f32], scratch: &mut [f32], radius: usize) {
    let Some(last) = line.len().checked_sub(1) else {
        return;
    };
    let at = |index: isize| line[index.clamp(0, last as isize) as usize];
    let radius = radius as isize;
    let window = (2 * radius + 1) as f32;
    let mut sum: f32 = (-radius..=radius).map(at).sum();
    for (index, out) in scratch.iter_mut().enumerate() {
        let index = index as isize;
        *out = sum / window;
        sum += at(index + radius + 1) - at(index - radius);
    }
    line.copy_from_slice(scratch);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spreads_an_impulse_and_keeps_its_mass() {
        let size = 21;
        let mut grid = vec![0.0; size * size];
        grid[10 * size + 10] = 1.0;
        box_blur(&mut grid, size, size, 2, 3);
        let total: f32 = grid.iter().sum();
        assert!((total - 1.0).abs() < 1e-3, "{total}");
        assert!(grid[10 * size + 10] < 1.0 && grid[10 * size + 12] > 0.0);
    }
}
