//! Minimum, conventional median, nearest-rank p95 and maximum of a nonempty sample.
pub fn distribution(values: &mut [f64]) -> [f64; 4] {
    values.sort_by(f64::total_cmp);
    let n = values.len();
    [
        values[0],
        (values[(n - 1) / 2] + values[n / 2]) / 2.,
        values[(95 * n).div_ceil(100) - 1],
        values[n - 1],
    ]
}
