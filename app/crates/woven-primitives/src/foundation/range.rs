pub fn snap_step(value: f64, min: f64, max: f64, step: f64) -> f64 {
    let value = value.clamp(min, max);
    if step <= 0. {
        return value;
    }
    let top = min + ((max - min) / step + 1e-9).floor() * step;
    let steps = ((value - min) / step).round();
    let snapped = (min + steps * step).clamp(min, top);
    round_to(snapped, decimals(step)).clamp(min, max)
}

pub fn decimals(step: f64) -> usize {
    let mut scaled = step.abs();
    let mut places = 0;
    while places < 10 && (scaled - scaled.round()).abs() > 1e-9 {
        scaled *= 10.;
        places += 1;
    }
    places
}

pub fn round_to(value: f64, places: usize) -> f64 {
    let scale = 10f64.powi(places as i32);
    (value * scale).round() / scale
}
