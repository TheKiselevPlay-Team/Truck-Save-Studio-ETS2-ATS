pub fn pixels() -> Vec<u8> {
    let mut rgba = Vec::new();
    for y in 0..64 {
        for x in 0..64 {
            let white = (12..52).contains(&x) && (17..24).contains(&y)
                || (24..49).contains(&y) && (68..87).contains(&(x * 3 + y))
                || (30..49).contains(&y) && (151..168).contains(&(x * 3 + y));
            let round = (x - 12_i32).min(51 - x).min(0).pow(2)
                + (y - 12_i32).min(51 - y).min(0).pow(2)
                <= 144;
            rgba.extend(if white {
                [255, 255, 255, 255]
            } else {
                [49, 99, 221, if round { 255 } else { 0 }]
            });
        }
    }
    rgba
}
